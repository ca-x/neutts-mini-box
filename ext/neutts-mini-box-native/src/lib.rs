use anyhow::{Context, ensure};
use neutts_engine as engine;
use nsh_core::prelude::*;
use rodio::{
    DeviceSinkBuilder,
    buffer::SamplesBuffer,
    cpal::{
        self,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    },
};
use std::sync::{Arc, Mutex};

#[native_module("neutts-mini-box-native")]
fn native(registry: &mut Registry) {
    registry.module::<Studio>();
}

static LAST: Mutex<Option<engine::Recording>> = Mutex::new(None);
static OUTPUT: Mutex<Option<rodio::MixerDeviceSink>> = Mutex::new(None);
static API: Mutex<Option<engine::http::Shutdown>> = Mutex::new(None);

async fn work(
    f: impl FnOnce() -> anyhow::Result<String> + Send + 'static,
) -> Result<String, String> {
    blocking(f)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}
fn record() -> anyhow::Result<engine::Wav> {
    let device = cpal::default_host()
        .default_input_device()
        .context("未发现麦克风")?;
    let cfg = device.default_input_config()?;
    let rate = cfg.sample_rate();
    let channels = usize::from(cfg.channels());
    let limit = rate as usize * 5;
    let samples = Arc::new(Mutex::new(Vec::with_capacity(limit)));
    let buf = Arc::clone(&samples);
    macro_rules! stream {
        ($t:ty) => {
            device.build_input_stream(
                cfg.into(),
                move |data: &[$t], _| {
                    let mut out = buf.lock().unwrap();
                    let left = limit - out.len();
                    out.extend(data.chunks_exact(channels).take(left).map(|frame| {
                        frame
                            .iter()
                            .map(|&x| cpal::Sample::to_sample::<f32>(x))
                            .sum::<f32>()
                            / channels as f32
                    }));
                },
                |err| eprintln!("{err}"),
                None,
            )?
        };
    }
    let mic = match cfg.sample_format() {
        cpal::SampleFormat::I16 => stream!(i16),
        cpal::SampleFormat::F32 => stream!(f32),
        cpal::SampleFormat::I32 => stream!(i32),
        _ => anyhow::bail!("不支持该麦克风格式"),
    };
    mic.play()?;
    std::thread::sleep(std::time::Duration::from_secs(5));
    drop(mic);
    let samples = std::mem::take(&mut *samples.lock().unwrap());
    ensure!(
        samples.iter().any(|x| x.abs() > 0.002),
        "未检测到声音，请检查麦克风权限"
    );
    Ok(engine::Wav {
        sample_rate: rate,
        samples,
    })
}
/// Desktop audio and inference.
#[module]
pub struct Studio;
#[module]
impl Studio {
    /// Available voices.
    pub async fn voices() -> Result<String, String> {
        work(|| Ok(engine::voices()?.to_string())).await
    }
    /// Generate audio locally.
    pub async fn speak(voice: String, text: String) -> Result<String, String> {
        work(move || {
            let a = engine::speech(&voice, &text)?;
            let msg = format!("{:.1} 秒 · 24 kHz · 单声道", a.duration_secs());
            *LAST.lock().unwrap() = Some(a);
            Ok(msg)
        })
        .await
    }
    /// Play the last result.
    pub async fn play() -> Result<String, String> {
        work(|| {
            let data = LAST
                .lock()
                .unwrap()
                .as_ref()
                .context("请先生成语音")?
                .samples
                .clone();
            let sink = DeviceSinkBuilder::open_default_sink()?;
            sink.mixer()
                .add(SamplesBuffer::new(1.try_into()?, 24000.try_into()?, data));
            *OUTPUT.lock().unwrap() = Some(sink);
            Ok(String::new())
        })
        .await
    }
    /// Stop playback.
    pub fn stop() {
        OUTPUT.lock().unwrap().take();
    }
    /// Save the last result.
    pub async fn save(path: String) -> Result<String, String> {
        work(move || {
            LAST.lock()
                .unwrap()
                .as_ref()
                .context("请先生成语音")?
                .save_wav(path)?;
            Ok("已保存 WAV".into())
        })
        .await
    }
    /// Capture five seconds and encode locally.
    pub async fn capture(name: String, lang: String, text: String) -> Result<String, String> {
        work(move || engine::create(&name, &lang, &text, &record()?)).await
    }
    /// Download or verify the local model.
    pub async fn models(source: String, japanese: bool) -> Result<String, String> {
        work(move || Ok(engine::models(&source, japanese)?.to_string())).await
    }
    /// Install or verify one independent speech recognition pack.
    pub async fn recognition(language: String, download: bool) -> Result<String, String> {
        work(move || Ok(engine::asr::models(&language, download)?.to_string())).await
    }
    /// Download status.
    pub fn progress() -> String {
        engine::progress()
    }
    /// Start or stop the local API.
    pub async fn server(bind: String, key: String) -> Result<String, String> {
        work(move || {
            let mut api = API.lock().unwrap();
            if bind.is_empty() {
                api.take();
                return Ok("服务已关闭".into());
            }
            *api = Some(engine::http::start(bind.parse()?, key)?);
            Ok(format!("正在监听 {bind}"))
        })
        .await
    }
}
