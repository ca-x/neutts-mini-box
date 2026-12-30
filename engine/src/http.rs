use anyhow::{Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, rejection::JsonRejection},
    http::StatusCode,
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;
use std::net::{SocketAddr, TcpListener};
use tokio::sync::oneshot;

#[derive(Deserialize)]
struct Speech {
    model: String,
    input: String,
    voice: String,
    response_format: Option<String>,
    speed: Option<f64>,
}
#[derive(Deserialize)]
struct Download {
    source: String,
    #[serde(default)]
    japanese: bool,
}
#[derive(Deserialize)]
struct Voice {
    name: String,
    language: String,
    text: String,
    pcm: String,
}

fn error(status: StatusCode, message: &str) -> Response {
    let kind = if status.is_server_error() {
        "server_error"
    } else {
        "invalid_request_error"
    };
    let body = json!({"error":{"message":message,"type":kind,"code":status.as_u16()}});
    (status, Json(body)).into_response()
}
async fn job<T: IntoResponse + Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Response {
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(v)) => v.into_response(),
        Ok(Err(e)) => error(
            if e.is::<super::Busy>() {
                StatusCode::TOO_MANY_REQUESTS
            } else {
                StatusCode::BAD_REQUEST
            },
            &e.to_string(),
        ),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Worker failed"),
    }
}
fn encode(req: Speech) -> Result<Response> {
    ensure!(
        matches!(
            req.model.as_str(),
            "neutts-mini-1" | "tts-1" | "tts-1-hd" | "gpt-4o-mini-tts"
        ),
        "Unknown model"
    );
    ensure!(req.speed.unwrap_or(1.) == 1., "Only speed 1 is supported");
    let format = req.response_format.as_deref().unwrap_or("mp3");
    ensure!(
        matches!(format, "wav" | "pcm" | "mp3"),
        "Use wav, pcm or mp3"
    );
    let audio = super::speech(&req.voice, &req.input)?;
    let (mime, body) = if format == "wav" {
        let mut data = Vec::new();
        audio.write_wav(&mut data)?;
        ("audio/wav", data)
    } else {
        let pcm: Vec<_> = audio
            .samples
            .iter()
            .map(|x| (x.clamp(-1., 1.) * 32767.) as i16)
            .collect();
        if format == "pcm" {
            (
                "application/octet-stream",
                pcm.into_iter().flat_map(i16::to_le_bytes).collect(),
            )
        } else {
            let config = shine_rs::Mp3EncoderConfig::new()
                .channels(1)
                .stereo_mode(shine_rs::StereoMode::Mono)
                .sample_rate(24000)
                .bitrate(64);
            ("audio/mpeg", shine_rs::encode_pcm_to_mp3(config, &pcm)?)
        }
    };
    Ok((
        [("content-type", mime), ("cache-control", "no-store")],
        body,
    )
        .into_response())
}
async fn speech(req: Result<Json<Speech>, JsonRejection>) -> Response {
    match req {
        Ok(Json(req)) => job(move || encode(req)).await,
        Err(e) => error(e.status(), &e.body_text()),
    }
}
async fn create(Json(v): Json<Voice>) -> Response {
    job(move || {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(&v.pcm)?;
        ensure!(
            bytes.len().is_multiple_of(2) && bytes.len() <= 960000,
            "Invalid PCM"
        );
        let wav = super::Wav {
            sample_rate: 24000,
            samples: bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&s| f32::from(i16::from_le_bytes(s)) / 32768.)
                .collect(),
        };
        super::create(&v.name, &v.language, &v.text, &wav).map(Json)
    })
    .await
}
fn authorized(headers: &axum::http::HeaderMap, key: &str) -> bool {
    if !key.is_empty() {
        return headers
            .get("authorization")
            .is_some_and(|v| v.as_bytes() == format!("Bearer {key}").as_bytes());
    }
    let Some(host) = headers.get("host").and_then(|h| h.to_str().ok()) else {
        return false;
    };
    let Ok(authority) = host.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    matches!(authority.host(), "localhost" | "127.0.0.1" | "[::1]")
        && headers
            .get("origin")
            .is_none_or(|o| o.to_str().ok().and_then(|s| s.strip_prefix("http://")) == Some(host))
}
#[derive(Deserialize)]
struct AsrPack {
    language: String,
    #[serde(default)]
    download: bool,
}
async fn asr_pack(Json(req): Json<AsrPack>) -> Response {
    job(move || super::asr::models(&req.language, req.download).map(Json)).await
}
async fn transcription(mut form: axum::extract::Multipart) -> Response {
    let mut audio = None;
    let mut model = String::new();
    let mut language = String::from("zh");
    let mut format = String::from("json");
    let bad = |msg: &str| error(StatusCode::BAD_REQUEST, msg);
    loop {
        let field = match form.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return error(e.status(), &e.body_text()),
        };
        let name = field.name().unwrap_or_default().to_owned();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(e) => return error(e.status(), &e.body_text()),
        };
        if name == "file" {
            if audio.replace(bytes).is_some() {
                return bad("Only one WAV file is accepted");
            }
            continue;
        }
        if bytes.len() > 100 {
            return bad("Invalid parameter length");
        }
        let Ok(value) = std::str::from_utf8(&bytes) else {
            return bad("Expected UTF-8");
        };
        match name.as_str() {
            "language" => language = value.to_owned(),
            "model" => model = value.to_owned(),
            "response_format" => format = value.to_owned(),
            "stream" if value == "false" => (),
            _ => return bad("Unsupported TinyASR parameter"),
        }
    }
    if model != "tinyasr" {
        return bad("Use model=tinyasr");
    }
    if !matches!(format.as_str(), "json" | "text") {
        return bad("Use response_format=json or text");
    }
    let Some(bytes) = audio else {
        return bad("Missing WAV file");
    };
    job(move || {
        let wav = super::Wav::decode(&bytes)?;
        let text = super::asr::transcribe(&language, &wav)?;
        let mut response = if format == "text" {
            text.into_response()
        } else {
            Json(json!({"text":text})).into_response()
        };
        response.headers_mut().insert(
            "cache-control",
            axum::http::HeaderValue::from_static("no-store"),
        );
        Ok(response)
    })
    .await
}
async fn catalog() -> Json<serde_json::Value> {
    Json(
        json!({"object":"list","data":[{"id":"neutts-mini-1","object":"model","owned_by":"neuphonic"},{"id":"tinyasr","object":"model","owned_by":"dkaraush"}]}),
    )
}
async fn download(Json(d): Json<Download>) -> Response {
    job(move || super::models(&d.source, d.japanese).map(Json)).await
}
async fn page() -> impl IntoResponse {
    const CSP: &str =
        "default-src 'self'; style-src 'unsafe-inline'; media-src blob:; frame-ancestors 'none'";
    (
        [("content-security-policy", CSP)],
        Html(include_str!("../../web/index.html")),
    )
}
fn routes(key: String) -> Router {
    let voices = get(|| async { job(|| super::voices().map(Json)).await })
        .post(create)
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024));
    Router::new()
        .route("/v1/audio/speech", post(speech))
        .route(
            "/v1/audio/transcriptions",
            post(transcription).layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        )
        .route("/api/asr/models", post(asr_pack))
        .route("/v1/models", get(catalog))
        .route("/api/voices", voices)
        .route("/api/models", post(download))
        .route("/api/progress", get(|| async { Json(super::progress()) }))
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            let accepted = authorized(req.headers(), &key);
            async move {
                if accepted {
                    next.run(req).await
                } else {
                    error(StatusCode::UNAUTHORIZED, "Invalid API key or origin")
                }
            }
        }))
        .route("/", get(page))
        .route(
            "/app.js",
            get(|| async {
                (
                    [("content-type", "text/javascript")],
                    include_str!("../../web/app.js"),
                )
            }),
        )
}
fn bind(addr: SocketAddr, key: &str) -> Result<TcpListener> {
    ensure!(
        addr.ip().is_loopback() || key.trim().len() >= 16,
        "非本机监听需要至少 16 位 API Key"
    );
    let listener = TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}
async fn serve(listener: TcpListener, key: String, stop: oneshot::Receiver<()>) -> Result<()> {
    axum::serve(tokio::net::TcpListener::from_std(listener)?, routes(key))
        .with_graceful_shutdown(async {
            let _ = stop.await;
        })
        .await?;
    Ok(())
}
pub type Shutdown = oneshot::Sender<()>;
pub fn start(addr: SocketAddr, key: String) -> Result<Shutdown> {
    let listener = bind(addr, &key)?;
    let (tx, rx) = oneshot::channel();
    let rt = tokio::runtime::Runtime::new()?;
    std::thread::Builder::new()
        .name("neutts-api".into())
        .spawn(move || {
            if let Err(e) = rt.block_on(serve(listener, key, rx)) {
                eprintln!("{e}")
            }
        })?;
    Ok(tx)
}
pub async fn run(addr: SocketAddr, key: String) -> Result<()> {
    let listener = bind(addr, &key)?;
    let (_tx, rx) = oneshot::channel();
    super::voices()?;
    eprintln!("NeuTTS Mini Box http://{addr}");
    serve(listener, key, rx).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_only_without_key() {
        assert!(bind("0.0.0.0:0".parse().unwrap(), "short").is_err());
        let mut h = axum::http::HeaderMap::new();
        h.insert("host", "localhost:8787".parse().unwrap());
        assert!(authorized(&h, ""));
        h.insert("origin", "https://other.example".parse().unwrap());
        assert!(!authorized(&h, ""));
        h.remove("origin");
        h.insert("host", "other.example".parse().unwrap());
        assert!(!authorized(&h, ""));
        assert!(!authorized(&h, "server-key"));
        h.insert("authorization", "Bearer server-key".parse().unwrap());
        assert!(authorized(&h, "server-key"));
    }
    #[test]
    fn reject_unsupported_format_before_inference() {
        let req = serde_json::from_str(
            r#"{"voice":"wei","input":"你好","response_format":"ogg","model":"tts-1"}"#,
        )
        .unwrap();
        assert!(encode(req).unwrap_err().to_string().contains("pcm"));
    }
}
