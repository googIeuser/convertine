use super::{
    EngineId, EngineManager, ProcessSpec,
    package::{unpack_tgz, unpack_zip},
    run_process,
};
use crate::{Error, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[derive(Debug, Clone, Serialize)]
pub struct EngineInstallSpec {
    pub id: EngineId,
    pub version: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    pub license: &'static str,
    pub license_url: &'static str,
    pub archive: &'static str,
}
pub fn manifest(id: EngineId) -> Result<EngineInstallSpec> {
    match id {
        // Pin adapted from Filee engines.json (MIT), commit 9a593de3; notice: LICENSES/Filee-MIT.txt.
        // Re-verified against the GyanD/codexffmpeg 9.0.2 GitHub release asset digest and size.
        EngineId::Ffmpeg => Ok(EngineInstallSpec {
            id,
            version: "9.0.2",
            url: "https://github.com/GyanD/codexffmpeg/releases/download/9.0.2/ffmpeg-9.0.2-full_build-shared.zip",
            sha256: "8d31e162f1616e37aab3fa2db991b97e1b8dbeb1c8465fd81a81be16ff91b328",
            bytes: 99899672,
            license: "GPL-3.0-or-later; separate process, not bundled",
            license_url: "https://www.gyan.dev/ffmpeg/builds/",
            archive: "zip",
        }),
        // Independently pinned from bblanchon/pdfium-binaries chromium/8138 asset digest.
        EngineId::Pdfium => Ok(EngineInstallSpec {
            id,
            version: "159.0.8138.0",
            url: "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8138/pdfium-win-x64.tgz",
            sha256: "8d48973e3eb472dda0f5f2435e595ac043f9f2219dd71883392f549445afa8a5",
            bytes: 4031929,
            license: "PDFium BSD-3-Clause + bundled third-party notices; binary build scripts MIT",
            license_url: "https://github.com/bblanchon/pdfium-binaries/blob/master/LICENSE",
            archive: "tgz",
        }),
        EngineId::Libredwg => Ok(EngineInstallSpec {
            id,
            version: "0.15",
            url: "https://github.com/LibreDWG/libredwg/releases/download/0.15/libredwg-0.15-win64.zip",
            sha256: "d1470a554df855d6adc6423e6e6dc564ff1ac64506d552c34816ce6b454e23da",
            bytes: 13193849,
            license: "GPL-3.0-or-later; separate process",
            license_url: "https://github.com/LibreDWG/libredwg/releases/tag/0.15",
            archive: "zip",
        }),
        EngineId::Pandoc => Ok(EngineInstallSpec {
            id,
            version: "3.14",
            url: "https://github.com/jgm/pandoc/releases/download/3.14/pandoc-3.14-windows-x86_64.zip",
            sha256: "0144b96e8c7b023fd382ec5ef5bdc475e873f1019d6fa72502492df2c9a94a3b",
            bytes: 43614099,
            license: "GPL-2.0-or-later; separate process",
            license_url: "https://github.com/jgm/pandoc/releases/tag/3.14",
            archive: "zip",
        }),
        EngineId::Heic => Ok(EngineInstallSpec {
            id,
            version: "1.9.0",
            url: "https://files.pythonhosted.org/packages/ac/3b/617a2479e8d0b834efebefb63f153b144c9d44424c78e99642522f9ef28f/pillow_heif-1.9.0-cp313-cp313-win_amd64.whl",
            sha256: "82ac7e36788841a933b63ce5621d6cb20631b3e6d82df8a7f934f5271f3a1610",
            bytes: 6633917,
            license: "BSD-3-Clause / LGPL / GPL (HEVC codecs); separate image worker",
            license_url: "https://pypi.org/project/pillow-heif/1.9.0/",
            archive: "zip",
        }),
        _ => Err(Error::Unsupported(
            "Managed installer unavailable; install from the official site (FFprobe comes with FFmpeg)".into(),
        )),
    }
}
fn validate_hash(mut input: impl Read, expected: &str) -> Result<()> {
    let mut hash = Sha256::new();
    let mut b = [0_u8; 65536];
    loop {
        let n = input.read(&mut b)?;
        if n == 0 {
            break;
        }
        hash.update(&b[..n]);
    }
    if format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Error::Verification(
            "Engine SHA-256 mismatch; nothing installed".into(),
        ))
    }
}
async fn cancellable<T>(
    future: impl std::future::Future<Output = Result<T>>,
    cancel: &AtomicBool,
) -> Result<T> {
    tokio::pin!(future);
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        tokio::select! {
            result = &mut future => return result,
            _ = tokio::time::sleep(Duration::from_millis(20)) => {}
        }
    }
}
impl EngineManager {
    /// Network access occurs only from this explicit, license-acknowledged installer call.
    pub fn install(
        &self,
        id: EngineId,
        accepted_license: bool,
        cancel: &AtomicBool,
        progress: &dyn Fn(u64, u64),
    ) -> Result<PathBuf> {
        let spec = manifest(id)?;
        if !accepted_license {
            return Err(Error::Usage(format!(
                "Accept the license before installation: {} — {}",
                spec.license, spec.license_url
            )));
        }
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        fs::create_dir_all(&self.root)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.root.join("install.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .map_err(|_| Error::Usage("Another engine installation is running".into()))?;
        // Only an install holding this lock creates stages, so any stage left
        // now belongs to an interrupted install (crash or forced exit).
        for entry in fs::read_dir(&self.root)?.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".engine-stage-")
                && entry.file_type().is_ok_and(|t| t.is_dir())
                && let Err(error) = fs::remove_dir_all(entry.path())
            {
                tracing::warn!(%error, "stale engine stage retained");
            }
        }
        let dest = self.root.join(id.key());
        if dest.exists() {
            return Err(Error::Usage(
                "Managed engine already exists; no files overwritten".into(),
            ));
        }
        if fs2::available_space(&self.root)? < spec.bytes.saturating_mul(5).max(32 * 1024 * 1024) {
            return Err(Error::Io(std::io::Error::other(
                "Insufficient engine installation disk space",
            )));
        }
        let stage = tempfile::Builder::new()
            .prefix(".engine-stage-")
            .tempdir_in(&self.root)?;
        let mut download = tempfile::tempfile_in(stage.path())?;
        let client = reqwest::Client::builder()
            .https_only(true)
            .user_agent(concat!(
                "Convertine/",
                env!("CARGO_PKG_VERSION"),
                " engine-installer"
            ))
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|e| Error::Io(std::io::Error::other(e)))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let mut response = runtime.block_on(cancellable(
            async {
                client
                    .get(spec.url)
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(|e| Error::Io(std::io::Error::other(e)))
            },
            cancel,
        ))?;
        if response.content_length().is_some_and(|n| n != spec.bytes) {
            return Err(Error::Verification(
                "Engine download length differs from pinned release".into(),
            ));
        }
        let mut bytes = 0;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            let part = runtime.block_on(cancellable(
                async {
                    response
                        .chunk()
                        .await
                        .map_err(|e| Error::Io(std::io::Error::other(e)))
                },
                cancel,
            ))?;
            let Some(part) = part else {
                break;
            };
            bytes += part.len() as u64;
            if bytes > spec.bytes {
                return Err(Error::Limit("Engine download exceeds pinned size".into()));
            }
            download.write_all(&part)?;
            progress(bytes, spec.bytes);
        }
        if bytes != spec.bytes {
            return Err(Error::Verification("Incomplete engine download".into()));
        }
        download.seek(SeekFrom::Start(0))?;
        validate_hash(&mut download, spec.sha256)?;
        download.seek(SeekFrom::Start(0))?;
        let extracted = stage.path().join("extracted");
        fs::create_dir(&extracted)?;
        if spec.archive == "zip" {
            unpack_zip(&mut download, &extracted, cancel)?;
        } else {
            unpack_tgz(&mut download, &extracted, cancel)?;
        }
        let executable = match id {
            EngineId::Ffmpeg => "ffmpeg.exe",
            EngineId::Pdfium => "pdfium.dll",
            EngineId::Libredwg => "dwg2dxf.exe",
            EngineId::Pandoc => "pandoc.exe",
            EngineId::Heic => "_pillow_heif.cp313-win_amd64.pyd",
            _ => unreachable!("unsupported managed engine"),
        };
        let candidates = walkdir::WalkDir::new(&extracted)
            .follow_links(false)
            .into_iter()
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| Error::Input(e.to_string()))?;
        let path = candidates
            .iter()
            .find(|e| e.file_type().is_file() && e.file_name() == executable)
            .ok_or_else(|| {
                Error::Verification("Engine executable missing from verified archive".into())
            })?
            .path();
        let bin = path
            .parent()
            .ok_or_else(|| Error::Verification("Engine directory".into()))?;
        let content = match id {
            EngineId::Ffmpeg | EngineId::Pdfium => {
                if !bin.ends_with("bin") {
                    return Err(Error::Verification(
                        "Unexpected engine archive layout".into(),
                    ));
                }
                bin.parent()
                    .ok_or_else(|| Error::Verification("Engine content directory".into()))?
            }
            _ => bin,
        };
        let commands: &[(&str, &str)] = match id {
            EngineId::Ffmpeg => &[("ffmpeg.exe", "-version"), ("ffprobe.exe", "-version")],
            EngineId::Libredwg | EngineId::Pandoc => &[(executable, "--version")],
            _ => &[],
        };
        for &(name, version_flag) in commands {
            let mut process = ProcessSpec::new(fs::canonicalize(bin.join(name))?);
            process.args.push(version_flag.into());
            process.timeout = Duration::from_secs(45);
            process.output_limit = 65536;
            run_process(&process, cancel, &|_| {})?;
        }
        fs::write(
            content.join("receipt.json"),
            serde_json::to_vec_pretty(&spec).map_err(|e| Error::Input(e.to_string()))?,
        )?;
        if cancel.load(Ordering::Acquire) {
            return Err(Error::Cancelled);
        }
        fs::rename(content, &dest)?;
        Ok(dest)
    }
}

#[cfg(test)]
mod tests {
    use super::super::package::safe_path;
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn cancelled_network_wait_is_prompt() {
        let flag = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(50));
                flag.store(true, Ordering::Release);
            });
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let start = std::time::Instant::now();
            assert!(matches!(
                rt.block_on(cancellable(std::future::pending::<Result<()>>(), &flag)),
                Err(Error::Cancelled)
            ));
            assert!(start.elapsed() < Duration::from_secs(1));
        });
    }
    #[test]
    fn archive_hash_and_license_consent_precede_any_install() {
        let d = tempfile::tempdir().unwrap();
        let m = EngineManager::new(d.path().join("engines"));
        assert!(
            m.install(EngineId::Ffmpeg, false, &AtomicBool::new(false), &|_, _| {})
                .is_err()
        );
        assert!(!m.root.exists());
        assert!(validate_hash(&b"payload"[..], &"0".repeat(64)).is_err());
        use sha2::{Digest, Sha256};
        assert!(
            validate_hash(
                &b"payload"[..],
                &format!("{:x}", Sha256::digest(b"payload"))
            )
            .is_ok()
        );
        assert!(manifest(EngineId::Libreoffice).is_err());
    }

    #[test]
    fn extraction_rejects_unsafe_paths_links_and_bombs() {
        for name in [
            "../escape",
            "/absolute",
            "C:/drive",
            "//server/share",
            "a/../../escape",
            "file:ads",
            "CON.txt",
            "a/NUL",
            "a/trailing.",
            "a/COM1.txt",
            "a\\..\\escape",
        ] {
            assert!(safe_path(name).is_err(), "accepted {name}");
        }
        assert_eq!(
            safe_path("bundle/bin/ffmpeg.exe").unwrap(),
            PathBuf::from("bundle/bin/ffmpeg.exe")
        );
        let d = tempfile::tempdir().unwrap();
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut bytes);
            zip.start_file("../escape", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"bad").unwrap();
            zip.finish().unwrap();
        }
        bytes.set_position(0);
        assert!(unpack_zip(bytes, d.path(), &AtomicBool::new(false)).is_err());
        assert!(!d.path().parent().unwrap().join("escape").exists());
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut bytes);
            zip.add_symlink("link", "outside", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.finish().unwrap();
        }
        bytes.set_position(0);
        assert!(unpack_zip(bytes, d.path(), &AtomicBool::new(false)).is_err());
    }

    #[test]
    fn tgz_handles_normal_dot_root_but_rejects_hardlinks_and_zip_ratio_bombs() {
        let d = tempfile::tempdir().unwrap();
        let mut compressed = Vec::new();
        {
            let gzip = flate2::write::GzEncoder::new(&mut compressed, flate2::Compression::fast());
            let mut tar = tar::Builder::new(gzip);
            let mut root = tar::Header::new_gnu();
            root.set_entry_type(tar::EntryType::Directory);
            root.set_size(0);
            root.set_mode(0o755);
            root.set_cksum();
            tar.append_data(&mut root, "./", Cursor::new([])).unwrap();
            let mut header = tar::Header::new_gnu();
            header.set_size(7);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, "./bin/pdfium.dll", Cursor::new(b"fixture"))
                .unwrap();
            tar.into_inner().unwrap().finish().unwrap();
        }
        unpack_tgz(Cursor::new(compressed), d.path(), &AtomicBool::new(false)).unwrap();
        assert_eq!(
            fs::read(d.path().join("bin/pdfium.dll")).unwrap(),
            b"fixture"
        );
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut bytes);
            zip.start_file(
                "bomb",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
            zip.write_all(&vec![0; 1024 * 1024]).unwrap();
            zip.finish().unwrap();
        }
        bytes.set_position(0);
        assert!(matches!(
            unpack_zip(bytes, d.path(), &AtomicBool::new(false)),
            Err(Error::Limit(_))
        ));
        let mut tar = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Link);
        h.set_size(0);
        h.set_mode(0o644);
        h.set_link_name("outside").unwrap();
        h.set_cksum();
        tar.append_data(&mut h, "hardlink", Cursor::new([]))
            .unwrap();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(&tar.into_inner().unwrap()).unwrap();
        assert!(
            unpack_tgz(
                Cursor::new(gzip.finish().unwrap()),
                d.path(),
                &AtomicBool::new(false)
            )
            .is_err()
        );
    }
}
