use anyhow::{Context, Result, ensure};
use neutts_mini_1::{
    Audio, Runtime, VoiceRegistry,
    download::{Downloader, Source},
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
pub mod asr;
pub mod http;

static JOB: Mutex<()> = Mutex::new(());
static PROGRESS: Mutex<String> = Mutex::new(String::new());
static ROOT: OnceLock<PathBuf> = OnceLock::new();
const ARCHIVE: &[u8] = include_bytes!(env!("ARCHIVE"));

pub fn progress() -> String {
    PROGRESS.lock().unwrap().clone()
}
fn root() -> Result<&'static Path> {
    if let Some(p) = ROOT.get() {
        return Ok(p);
    }
    let base = std::env::var_os("NEUTTS_DATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("NETTS_DATA").map(PathBuf::from))
        .or_else(|| {
            dirs::data_local_dir().map(|p| {
                let new = p.join("neutts-mini-box");
                let old = p.join("netts-mini-box");
                if !new.exists() && old.join("instance.lock").is_file() {
                    old
                } else {
                    new
                }
            })
        })
        .context("Set NEUTTS_DATA")?;
    ensure!(base.is_absolute(), "NEUTTS_DATA must be an absolute path");
    let mut dirs = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dirs.mode(0o700);
    }
    dirs.recursive(true).create(base.join("models"))?;
    let lock = fs::File::create(base.join("instance.lock"))?;
    lock.try_lock().context("Data directory already in use")?;
    if !ARCHIVE.is_empty() {
        for item in tar::Archive::new(ARCHIVE).entries()? {
            let mut item = item?;
            let path = base.join(item.path()?);
            if item.header().entry_type().is_dir() {
                fs::create_dir_all(path)?;
                continue;
            }
            if path.starts_with(base.join("models")) && path.exists() {
                continue;
            }
            let parent = path.parent().unwrap();
            fs::create_dir_all(parent)?;
            let mut temp = tempfile::NamedTempFile::new_in(parent)?;
            std::io::copy(&mut item, &mut temp)?;
            #[cfg(unix)]
            if path.ends_with("runtime/neko-tinyasr") {
                use std::os::unix::fs::PermissionsExt;
                temp.as_file()
                    .set_permissions(fs::Permissions::from_mode(0o700))?;
            }
            temp.persist(path)?;
        }
    }
    static LOCK: OnceLock<fs::File> = OnceLock::new();
    LOCK.set(lock).unwrap();
    Ok(ROOT.get_or_init(|| base))
}
fn exclusive<T>(f: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    let _job = JOB.try_lock().map_err(|_| Busy)?;
    let result = f(root()?);
    PROGRESS.lock().unwrap().clear();
    result
}
fn runtime(base: &Path) -> Result<Runtime> {
    let dir = if ARCHIVE.is_empty() {
        PathBuf::from(
            std::env::var_os("NEUTTS_RUNTIME")
                .context("Set NEUTTS_RUNTIME or build with NEUTTS_BUNDLE")?,
        )
    } else {
        base.join("runtime")
    };
    ensure!(dir.is_absolute(), "Use an absolute runtime directory");
    // SAFETY: release builds unpack the pinned official wheel into a private data directory;
    // source builds require an explicit, trusted NeuTTS 2.0.1 runtime path.
    unsafe { Ok(Runtime::load(dir)?) }
}
pub fn voices() -> Result<Value> {
    exclusive(|base| {
        let reg = VoiceRegistry::open(&runtime(base)?, base.join("voices"))?;
        Ok(Value::Array(
            reg.list()
                .map(|v| json!({"name":v.name,"language":v.language.as_str()}))
                .collect(),
        ))
    })
}
// The process holds the directory lock for its lifetime. Only verified SDK downloads
// can replace a file after this check. External edits while running are unsupported.
fn open_model(rt: &Runtime, base: &Path) -> Result<neutts_mini_1::Model> {
    static VERIFIED: OnceLock<()> = OnceLock::new();
    let dir = base.join("models");
    if VERIFIED.get().is_none() {
        let reports = Downloader::new(Source::ModelScope)
            .with_voice_encoder()
            .verify(&dir)?;
        for file in reports {
            ensure!(
                file.status == neutts_mini_1::download::FileStatus::Valid,
                "Repair {} in Models",
                file.file
            );
        }
        VERIFIED.get_or_init(|| ());
    }
    Ok(rt.open(dir)?)
}
pub fn models(action: &str, japanese: bool) -> Result<Value> {
    exclusive(|base| {
        let dir = base.join("models");
        let source = match action {
            "hf" => Source::HuggingFace,
            "ms" | "check" => Source::ModelScope,
            _ => anyhow::bail!("Invalid source"),
        };
        let mut d = Downloader::new(source).with_voice_encoder();
        if japanese {
            d = d.with_japanese()
        }
        if action != "check" {
            d.download_with_transport(&dir, fetch, |p| {
                *PROGRESS.lock().unwrap() =
                    format!("{} · {}%", p.file, p.bytes * 100 / p.total.max(1))
            })?;
        }
        Ok(Value::Array(
            d.verify(dir)?
                .into_iter()
                .map(|r| json!({"name":r.file,"bytes":r.size,"status":format!("{:?}",r.status)}))
                .collect(),
        ))
    })
}
pub fn create(name: &str, lang: &str, text: &str, wav: &Wav) -> Result<String> {
    let recognized;
    let text = if text.is_empty() {
        recognized = asr::transcribe(lang, wav)?;
        ensure!(!recognized.is_empty(), "TinyASR: no speech detected");
        &recognized
    } else {
        text
    };
    exclusive(|base| {
        ensure!(
            !name.is_empty()
                && name.len() <= 48
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
            "音色名限 1–48 位英文、数字、- 或 _"
        );
        ensure!(
            !text.trim().is_empty() && text.len() <= 4096,
            "请填写录音原文"
        );
        let lang = lang.parse()?;
        let rt = runtime(base)?;
        let dir = base.join("voices");
        let mut reg = VoiceRegistry::open(&rt, &dir)?;
        // Publish the registry last. Interrupted encodes cannot reserve a voice ID.
        let staged = tempfile::Builder::new()
            .prefix("voice-")
            .suffix(".mtv")
            .tempfile_in(&dir)?
            .into_temp_path();
        let out = staged.to_path_buf();
        ensure!(!reg.list().any(|v| v.name == name), "音色名已存在");
        let mut model = open_model(&rt, base)?;
        let warnings = model.create_voice(&wav.samples, wav.sample_rate, text, lang, &out)?;
        fs::File::options().write(true).open(&out)?.sync_all()?;
        staged.keep()?;
        if let Err(e) = reg.register(name, &out, text, lang) {
            let _ = fs::remove_file(&out);
            return Err(e.into());
        }
        Ok(if warnings.is_empty() {
            format!("已添加 {name}")
        } else {
            format!("已添加 {name} · {warnings:?}")
        })
    })
}
pub fn speech(voice: &str, input: &str) -> Result<Audio> {
    exclusive(|base| {
        ensure!(
            !input.trim().is_empty() && input.chars().count() <= 4096,
            "请输入 1–4096 个字符"
        );
        let rt = runtime(base)?;
        let reg = VoiceRegistry::open(&rt, base.join("voices"))?;
        let mut model = open_model(&rt, base)?;
        Ok(model.voice(&reg, voice)?.synthesize_long(input)?)
    })
}
pub use neutts_mini_1::Audio as Recording;
fn fetch(url: &str) -> std::io::Result<impl std::io::Read + use<>> {
    use std::{io, time::Duration};
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_per_read(Some(Duration::from_secs(90)))
        .build()
        .new_agent();
    let mut req = agent.get(url);
    if url.starts_with("https://huggingface.co/") {
        let token = std::env::var("HF_TOKEN")
            .map_err(|_| io::Error::other("请设置 HF_TOKEN 并接受模型许可"))?;
        let mut h = ureq::http::HeaderValue::from_str(&format!("Bearer {}", token.trim()))
            .map_err(io::Error::other)?;
        h.set_sensitive(true);
        req = req.header("Authorization", h);
    }
    Ok(req
        .call()
        .map_err(ureq::Error::into_io)?
        .into_body()
        .into_reader())
}
#[derive(Debug)]
struct Busy;
impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("忙碌中，请稍后重试")
    }
}
impl std::error::Error for Busy {}

pub use neutts_mini_1::Wav;
