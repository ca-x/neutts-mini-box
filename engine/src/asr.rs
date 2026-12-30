//! Offline ASR. Language packs are installed explicitly, never on an audio request.
use super::Wav;
use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pack {
    id: String,
    languages: Vec<String>,
    compressed_bytes: u64,
    compressed_sha256: String,
    bytes: u64,
    sha256: String,
}
// ASR files are disjoint from the TTS registry. Initialize under the shared
// root lock once, then serialize only pack replacement and recognition.
fn exclusive<T>(work: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    static ASR: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ASR.try_lock().map_err(|_| super::Busy)?;
    let base = match super::ROOT.get() {
        Some(dir) => dir.as_path(),
        None => super::exclusive(|_| super::root())?,
    };
    work(base)
}
fn packs() -> Result<Vec<Pack>> {
    Ok(serde_json::from_str(include_str!("tinyasr.json"))?)
}
fn resolve(lang: &str) -> Result<(Pack, &str)> {
    let lang = match lang {
        "zh" | "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "en-GB" | "en-US" => "en",
        s => s,
    };
    let pack = packs()?
        .into_iter()
        .find(|p| p.languages.iter().any(|l| l == lang))
        .context("Unsupported TinyASR language")?;
    Ok((pack, lang))
}
fn verified(mut input: impl Read, size: u64, hash: &str, mut output: impl Write) -> Result<()> {
    let mut digest = Sha256::new();
    let mut buf = [0; 65536];
    let mut total = 0;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= size, "TinyASR pack too large");
        digest.update(&buf[..n]);
        output.write_all(&buf[..n])?;
    }
    ensure!(
        total == size && format!("{:x}", digest.finalize()) == hash,
        "TinyASR SHA-256 mismatch"
    );
    Ok(())
}
impl Pack {
    fn path(&self, base: &Path) -> PathBuf {
        base.join("models/asr").join(format!("{}.tzf", self.id))
    }
    fn install(&self, path: &Path) -> Result<()> {
        let url = format!(
            "https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models/{}.tzf.gz",
            self.id
        );
        let dir = path.parent().context("Invalid ASR directory")?;
        fs::create_dir_all(dir)?;
        let offline = path.with_extension("tzf.gz");
        if offline.is_file() {
            return self.unpack(path, fs::File::open(offline)?);
        }
        // Keep incomplete transfers separate from usable weights. A subsequent
        // download can continue without re-fetching the entire GitHub object.
        let part = path.with_extension("tzf.gz.part");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part)?;
        let mut offset = file.metadata()?.len();
        if offset >= self.compressed_bytes {
            file.set_len(0)?;
            offset = 0;
        }
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .timeout_global(Some(std::time::Duration::from_secs(600)))
            .build()
            .new_agent();
        let mut req = agent.get(url);
        if offset > 0 {
            req = req.header("Range", format!("bytes={offset}-"));
        }
        let response = req.call()?;
        if response.status() == 206 {
            let expected = format!(
                "bytes {offset}-{}/{}",
                self.compressed_bytes - 1,
                self.compressed_bytes
            );
            ensure!(
                response
                    .headers()
                    .get("Content-Range")
                    .is_some_and(|v| v.as_bytes() == expected.as_bytes()),
                "Unexpected TinyASR download range"
            );
        } else {
            ensure!(
                response.status() == 200,
                "Unexpected TinyASR download response"
            );
            file.set_len(0)?;
            offset = 0;
        }
        let mut reader = response
            .into_body()
            .into_reader()
            .take(self.compressed_bytes - offset + 1);
        let count = std::io::copy(&mut reader, &mut file)?;
        drop(file);
        ensure!(
            count + offset == self.compressed_bytes,
            "Incomplete TinyASR pack; retry to resume"
        );
        let result = self.unpack(path, fs::File::open(&part)?);
        let _ = fs::remove_file(part);
        result
    }
    fn unpack(&self, path: &Path, source: impl Read) -> Result<()> {
        let dir = path.parent().context("Invalid ASR directory")?;
        fs::create_dir_all(dir)?;
        let mut compressed = Vec::new();
        verified(
            source,
            self.compressed_bytes,
            &self.compressed_sha256,
            &mut compressed,
        )?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        verified(
            GzDecoder::new(&compressed[..]),
            self.bytes,
            &self.sha256,
            &mut tmp,
        )?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
}
pub fn models(language: &str, download: bool) -> Result<Value> {
    let (p, _) = resolve(language)?;
    exclusive(|base| {
        let path = p.path(base);
        let mut status = match fs::File::open(&path) {
            Ok(f) => {
                if verified(f, p.bytes, &p.sha256, std::io::sink()).is_ok() {
                    "Valid"
                } else {
                    "Corrupt"
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "Missing",
            Err(e) => return Err(e.into()),
        };
        if download && status != "Valid" {
            p.install(&path)?;
            status = "Valid";
        }
        Ok(json!([{"name":format!("TinyASR · {}",p.id),"bytes":p.bytes,"status":status}]))
    })
}
fn pcm(wav: &Wav) -> Result<Vec<u8>> {
    let rate = wav.sample_rate as usize;
    ensure!(
        (8000..=192000).contains(&rate)
            && !wav.samples.is_empty()
            && wav.samples.len() <= rate * 60,
        "Expected nonempty WAV audio up to 60 seconds"
    );
    let len = wav.samples.len() * 16000 / rate;
    let mut bytes = Vec::with_capacity(len * 2);
    for i in 0..len {
        let start = i * rate / 16000;
        let end = ((i + 1) * rate / 16000).max(start + 1);
        let slice = &wav.samples[start..end];
        let sample = slice.iter().sum::<f32>() / slice.len() as f32;
        bytes.extend_from_slice(&((sample.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
    }
    Ok(bytes)
}
pub fn transcribe(language: &str, wav: &Wav) -> Result<String> {
    let (pack, lang) = resolve(language)?;
    exclusive(|base| {
        let path = pack.path(base);
        ensure!(
            path.is_file(),
            "请先下载 TinyASR 语言包 / Install TinyASR {} in Models",
            pack.id
        );
        let exe = std::env::var_os("NEUTTS_TINYASR")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                base.join("runtime")
                    .join(format!("neko-tinyasr{}", std::env::consts::EXE_SUFFIX))
            });
        ensure!(exe.is_absolute(), "NEUTTS_TINYASR must be an absolute path");
        let bytes = pcm(wav)?;
        let mut cmd = Command::new(exe);
        for secret in ["NEUTTS_API_KEY", "NETTS_API_KEY", "HF_TOKEN"] {
            cmd.env_remove(secret);
        }
        cmd.arg(path)
            .arg(pack.sha256)
            .arg(lang)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd.spawn().context("Cannot start neko-tinyasr")?;
        let write = child
            .stdin
            .take()
            .context("Missing TinyASR stdin")?
            .write_all(&bytes);
        let out = child.wait_with_output()?;
        ensure!(out.status.success(), "TinyASR failed; verify language pack");
        write?;
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires TINYASR_ZH_GZ pointing to the pinned zh.tzf.gz"]
    fn install_real_pack() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let pack = resolve("zh")?.0;
        let path = pack.path(temp.path());
        fs::create_dir_all(path.parent().unwrap())?;
        fs::copy(
            std::env::var("TINYASR_ZH_GZ")?,
            path.with_extension("tzf.gz"),
        )?;
        pack.install(&path)?;
        verified(
            fs::File::open(path)?,
            pack.bytes,
            &pack.sha256,
            std::io::sink(),
        )
    }
    #[test]
    fn failed_download_preserves_previous_pack() {
        let tmp = tempfile::tempdir().unwrap();
        let pack = resolve("zh").unwrap().0;
        let path = tmp.path().join("zh.tzf");
        fs::write(&path, b"previous").unwrap();
        assert!(pack.unpack(&path, &b"bad"[..]).is_err());
        assert_eq!(fs::read(path).unwrap(), b"previous");
    }
    #[test]
    fn aliases() {
        assert_eq!(resolve("zh").unwrap().1, "zh-Hans");
        assert_eq!(resolve("en-GB").unwrap().0.id, "en-es-it-pt");
        assert!(resolve("../zh").is_err());
    }
    #[test]
    fn duration() {
        for rate in [8000, 16000, 24000, 44100, 48000] {
            let w = Wav {
                sample_rate: rate,
                samples: vec![0.; rate as usize],
            };
            assert_eq!(pcm(&w).unwrap().len(), 32000);
        }
    }
    #[test]
    fn integrity() {
        let hash = format!("{:x}", Sha256::digest(b"ok"));
        for data in ["x", "no", "ok!"] {
            assert!(verified(data.as_bytes(), 2, &hash, Vec::new()).is_err())
        }
        verified(&b"ok"[..], 2, &hash, Vec::new()).unwrap();
    }
}
