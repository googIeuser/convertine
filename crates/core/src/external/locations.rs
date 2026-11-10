use super::EngineId;
use std::path::{Path, PathBuf};
pub fn installation_dirs(
    id: EngineId,
    program_roots: &[PathBuf],
    local: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs = vec![];
    for root in program_roots.iter().filter(|p| p.is_absolute()) {
        match id {
            EngineId::Libreoffice => dirs.push(root.join("LibreOffice/program")),
            EngineId::Pandoc => dirs.push(root.join("Pandoc")),
            _ => {}
        }
    }
    if id == EngineId::Pandoc
        && let Some(local) = local.filter(|p| p.is_absolute())
    {
        dirs.push(local.join("Pandoc"));
    }
    dirs
}
pub(super) fn installed(id: EngineId) -> Vec<PathBuf> {
    let roots = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut paths = installation_dirs(id, &roots, local.as_deref());
    #[cfg(windows)]
    if id == EngineId::Libreoffice {
        use windows_sys::Win32::System::Registry::*;
        for key in [
            r"SOFTWARE\LibreOffice",
            r"SOFTWARE\LibreOffice\UNO\InstallPath",
        ] {
            for value in ["", "Path", "InstallPath", "INSTALLLOCATION"] {
                for view in [RRF_SUBKEY_WOW6464KEY, RRF_SUBKEY_WOW6432KEY] {
                    let key = key.encode_utf16().chain([0]).collect::<Vec<_>>();
                    let value = value.encode_utf16().chain([0]).collect::<Vec<_>>();
                    let mut data = [0u16; 2048];
                    let mut len = (data.len() * 2) as u32;
                    let status = unsafe {
                        RegGetValueW(
                            HKEY_LOCAL_MACHINE,
                            key.as_ptr(),
                            value.as_ptr(),
                            RRF_RT_REG_SZ | view,
                            std::ptr::null_mut(),
                            data.as_mut_ptr().cast(),
                            &mut len,
                        )
                    };
                    if status == 0 {
                        let p = PathBuf::from(String::from_utf16_lossy(
                            &data[..data.iter().position(|n| *n == 0).unwrap_or(data.len())],
                        ));
                        if p.is_absolute() {
                            paths.push(p.join("program"));
                            paths.push(p);
                        }
                    }
                }
            }
        }
    }
    paths
}
