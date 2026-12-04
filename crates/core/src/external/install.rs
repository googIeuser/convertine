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
    /// Same pinned bytes from a second official host (tried when `url` fails).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_url: Option<&'static str>,
    pub sha256: &'static str,
    pub bytes: u64,
    pub license: &'static str,
    pub license_url: &'static str,
    pub archive: &'static str,
}
/// Engines Convertine installs by itself (setup and first launch), smallest first.
/// FFprobe ships with FFmpeg.
pub const AUTO_ENGINES: [EngineId; 6] = [
    EngineId::Pdfium,
    EngineId::Heic,
    EngineId::Libredwg,
    EngineId::Pandoc,
    EngineId::Ffmpeg,
    EngineId::Libreoffice,
];
pub fn manifest(id: EngineId) -> Result<EngineInstallSpec> {
    match id {
        // Official TDF MSI, unpacked per user with an administrative install
        // (`msiexec /a`): no elevation, nothing registered system-wide.
        EngineId::Libreoffice => Ok(EngineInstallSpec {
            id,
            version: "26.8.3",
            url: "https://download.documentfoundation.org/libreoffice/stable/26.8.3/win/x86_64/LibreOffice_26.8.3_Win_x86-64.msi",
            fallback_url: Some(
                "https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/win/x86_64/LibreOffice_26.8.3.1_Win_x86-64.msi",
            ),
            sha256: "0e6918c273eabbdbbd800ee0dacbbf130a14c13c2e4cec861b06dd59e015bf94",
            bytes: 376311808,
            license: "MPL-2.0 / LGPL-3.0-or-later; separate process",
            license_url: "https://www.libreoffice.org/about-us/licenses/",
            archive: "msi",
        }),
        // Pin adapted from Filee engines.json (MIT), commit 9a593de3; notice: LICENSES/Filee-MIT.txt.
        // Re-verified against the GyanD/codexffmpeg 9.0.2 GitHub release asset digest and size.
        EngineId::Ffmpeg => Ok(EngineInstallSpec {
            id,
            version: "9.0.2",
            url: "https://github.com/GyanD/codexffmpeg/releases/download/9.0.2/ffmpeg-9.0.2-full_build-shared.zip",
            fallback_url: None,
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
            fallback_url: None,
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
            fallback_url: None,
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
            fallback_url: None,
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
            fallback_url: None,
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
        // The MSI is unpacked next to its own copy, so it needs more headroom.
        let headroom = if spec.archive == "msi" { 7 } else { 5 };
        if fs2::available_space(&self.root)?
            < spec.bytes.saturating_mul(headroom).max(32 * 1024 * 1024)
        {
            return Err(Error::Io(std::io::Error::other(
                "Insufficient engine installation disk space",
            )));
        }
        let stage = tempfile::Builder::new()
            .prefix(".engine-stage-")
            .tempdir_in(&self.root)?;
        let download_path = stage.path().join(format!("download.{}", spec.archive));
        let mut download = fs::OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&download_path)?;
        let client = reqwest::Client::builder()
            .https_only(true)
            .user_agent(concat!(
                "Convertine/",
                env!("CARGO_PKG_VERSION"),
                " engine-installer"
            ))
            .connect_timeout(Duration::from_secs(15))
            // At least 10 minutes, or 128 KiB/s for large packages.
            .timeout(Duration::from_secs((spec.bytes / (128 * 1024)).max(600)))
            .build()
            .map_err(|e| Error::Io(std::io::Error::other(e)))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let mut result = Err(Error::Io(std::io::Error::other("Engine download")));
        for url in std::iter::once(spec.url).chain(spec.fallback_url) {
            result = fetch(
                &client,
                &runtime,
                url,
                &spec,
                &mut download,
                cancel,
                progress,
            );
            match &result {
                Ok(()) | Err(Error::Cancelled) => break,
                Err(error) => tracing::warn!(%error, url, "engine download failed"),
            }
        }
        result?;
        download.seek(SeekFrom::Start(0))?;
        validate_hash(&mut download, spec.sha256)?;
        download.seek(SeekFrom::Start(0))?;
        let extracted = stage.path().join("extracted");
        fs::create_dir(&extracted)?;
        match spec.archive {
            "zip" => unpack_zip(&mut download, &extracted, cancel)?,
            "msi" => {
                drop(download);
                unpack_msi(&download_path, &extracted, cancel)?;
            }
            _ => unpack_tgz(&mut download, &extracted, cancel)?,
        }
        let executable = match id {
            EngineId::Ffmpeg => "ffmpeg.exe",
            EngineId::Pdfium => "pdfium.dll",
            EngineId::Libredwg => "dwg2dxf.exe",
            EngineId::Pandoc => "pandoc.exe",
            EngineId::Heic => "_pillow_heif.cp313-win_amd64.pyd",
            EngineId::Libreoffice => "soffice.com",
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
            EngineId::Ffmpeg | EngineId::Pdfium | EngineId::Libreoffice => {
                let expected = if id == EngineId::Libreoffice {
                    "program"
                } else {
                    "bin"
                };
                if !bin.ends_with(expected) {
                    return Err(Error::Verification(
                        "Unexpected engine archive layout".into(),
                    ));
                }
                bin.parent()
                    .ok_or_else(|| Error::Verification("Engine content directory".into()))?
            }
            _ => bin,
        };
        if id == EngineId::Libreoffice {
            arrange_office(content)?;
        }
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
    /// Automatic engines that are neither managed nor found on PATH/known
    /// install folders. FFmpeg counts as missing without FFprobe.
    pub fn missing_engines(&self) -> Result<Vec<EngineId>> {
        let mut missing = Vec::new();
        for id in AUTO_ENGINES {
            let present = self.resolve(id)?.is_some()
                && (id != EngineId::Ffmpeg || self.resolve(EngineId::Ffprobe)?.is_some());
            if !present {
                missing.push(id);
            }
        }
        Ok(missing)
    }
    /// Installs every missing automatic engine; one failure does not stop the
    /// rest. Returns the failures (empty when everything is present).
    pub fn install_missing(
        &self,
        cancel: &AtomicBool,
        progress: &dyn Fn(EngineId, u64, u64),
    ) -> Result<Vec<(EngineId, Error)>> {
        let mut failures = Vec::new();
        for id in self.missing_engines()? {
            if cancel.load(Ordering::Acquire) {
                return Err(Error::Cancelled);
            }
            match self.install(id, true, cancel, &|done, total| progress(id, done, total)) {
                Ok(_) => {}
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(error) => failures.push((id, error)),
            }
        }
        Ok(failures)
    }
}
/// Downloads one pinned package from `url` into `file` (truncated first).
fn fetch(
    client: &reqwest::Client,
    runtime: &tokio::runtime::Runtime,
    url: &str,
    spec: &EngineInstallSpec,
    file: &mut fs::File,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64, u64),
) -> Result<()> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    let mut response = runtime.block_on(cancellable(
        async {
            client
                .get(url)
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
        file.write_all(&part)?;
        progress(bytes, spec.bytes);
    }
    if bytes != spec.bytes {
        return Err(Error::Verification("Incomplete engine download".into()));
    }
    Ok(())
}
/// Administrative install: Windows Installer copies the files into `target`
/// without registering anything or asking for elevation.
fn unpack_msi(msi: &std::path::Path, target: &std::path::Path, cancel: &AtomicBool) -> Result<()> {
    let system = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| Error::Unsupported("Windows Installer unavailable".into()))?;
    let mut process = ProcessSpec::new(system.join("System32").join("msiexec.exe"));
    let quoted = |p: &std::path::Path| format!("\"{}\"", p.display());
    process.raw_args = vec![
        "/a".into(),
        quoted(msi).into(),
        "/qn".into(),
        format!("TARGETDIR={}", quoted(target)).into(),
    ];
    process.timeout = Duration::from_secs(1800);
    process.output_limit = 65536;
    super::process::run_process_in(&process, target, cancel, &|_| {})?;
    Ok(())
}
/// Makes an administrative LibreOffice image self-contained: bundled fonts
/// move to `share/fonts/truetype` (loaded as application fonts), the Visual C++
/// runtime goes next to `soffice.exe`, and installer leftovers are removed.
pub(crate) fn arrange_office(root: &std::path::Path) -> Result<()> {
    let program = root.join("program");
    let fonts = root.join("Fonts");
    if fonts.is_dir() {
        let dest = root.join("share").join("fonts").join("truetype");
        fs::create_dir_all(&dest)?;
        for entry in fs::read_dir(&fonts)? {
            let entry = entry?;
            let target = dest.join(entry.file_name());
            if entry.file_type()?.is_file() && !target.exists() {
                fs::rename(entry.path(), target)?;
            }
        }
        fs::remove_dir_all(&fonts)?;
    }
    let runtime = root.join("System64");
    if runtime.is_dir() {
        for entry in fs::read_dir(&runtime)? {
            let entry = entry?;
            let target = program.join(entry.file_name());
            if entry.file_type()?.is_file() && !target.exists() {
                fs::rename(entry.path(), target)?;
            }
        }
    }
    for leftover in ["System", "System64"] {
        let dir = root.join(leftover);
        if dir.is_dir() {
            fs::remove_dir_all(dir)?;
        }
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("msi"))
        {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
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
        assert!(manifest(EngineId::Ffprobe).is_err());
        // Every automatic engine has a pinned managed package.
        for id in AUTO_ENGINES {
            let spec = manifest(id).unwrap();
            assert_eq!(spec.sha256.len(), 64, "{id:?}");
            assert!(spec.url.starts_with("https://"), "{id:?}");
            assert!(spec.fallback_url.is_none_or(|u| u.starts_with("https://")));
        }
    }

    #[test]
    fn missing_engines_counts_ffmpeg_without_ffprobe_and_skips_present_ones() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("engines");
        let m = EngineManager::new(root.clone());
        fs::create_dir_all(root.join("pdfium/bin")).unwrap();
        fs::write(root.join("pdfium/bin/pdfium.dll"), b"planted").unwrap();
        fs::create_dir_all(root.join("ffmpeg/bin")).unwrap();
        fs::write(root.join("ffmpeg/bin/ffmpeg.exe"), b"planted").unwrap();
        let after = m.missing_engines().unwrap();
        assert!(!after.contains(&EngineId::Pdfium));
        // Without FFprobe (managed or on PATH) FFmpeg still counts as missing.
        if m.resolve(EngineId::Ffprobe).unwrap().is_none() {
            assert!(after.contains(&EngineId::Ffmpeg));
        }
        fs::write(root.join("ffmpeg/bin/ffprobe.exe"), b"planted").unwrap();
        assert!(!m.missing_engines().unwrap().contains(&EngineId::Ffmpeg));
    }

    #[test]
    fn office_image_becomes_self_contained() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        for dir in ["program", "share", "Fonts", "System", "System64"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("program/soffice.com"), b"x").unwrap();
        fs::write(root.join("program/msvcp140.dll"), b"bundled").unwrap();
        fs::write(root.join("Fonts/LiberationSans-Regular.ttf"), b"font").unwrap();
        fs::write(root.join("System64/vcruntime140_1.dll"), b"rt64").unwrap();
        fs::write(root.join("System64/msvcp140.dll"), b"system").unwrap();
        fs::write(root.join("System/vcruntime140.dll"), b"rt32").unwrap();
        fs::write(root.join("LibreOffice.msi"), b"copy").unwrap();
        arrange_office(root).unwrap();
        assert_eq!(
            fs::read(root.join("share/fonts/truetype/LiberationSans-Regular.ttf")).unwrap(),
            b"font"
        );
        assert_eq!(
            fs::read(root.join("program/vcruntime140_1.dll")).unwrap(),
            b"rt64"
        );
        // Files already shipped in program/ win over the runtime copies.
        assert_eq!(
            fs::read(root.join("program/msvcp140.dll")).unwrap(),
            b"bundled"
        );
        for gone in ["Fonts", "System", "System64", "LibreOffice.msi"] {
            assert!(!root.join(gone).exists(), "{gone}");
        }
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
