#[derive(serde::Serialize)]
pub struct DisplayRoot {
    pub name: String,
    pub path: String,
}
fn with_variants(
    roots: Vec<(String, String)>,
    variants: impl Fn(&str) -> Vec<String>,
) -> Vec<DisplayRoot> {
    let mut result: Vec<DisplayRoot> = Vec::new();
    for (name, path) in roots {
        let aliases = variants(&path);
        for path in std::iter::once(path).chain(aliases) {
            if !result
                .iter()
                .any(|r| r.name == name && r.path.eq_ignore_ascii_case(&path))
            {
                result.push(DisplayRoot {
                    name: name.clone(),
                    path,
                });
            }
        }
    }
    result
}
pub fn roots() -> Vec<DisplayRoot> {
    let env = [
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "TEMP",
        "ProgramFiles",
        "ProgramFiles(x86)",
    ]
    .into_iter()
    .filter_map(|name| {
        std::env::var_os(name).map(|p| (name.into(), p.to_string_lossy().into_owned()))
    })
    .collect();
    with_variants(env, windows_variants)
}
#[cfg(windows)]
fn windows_variants(path: &str) -> Vec<String> {
    type Convert = unsafe extern "system" fn(*const u16, *mut u16, u32) -> u32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLongPathNameW(input: *const u16, output: *mut u16, size: u32) -> u32;
        fn GetShortPathNameW(input: *const u16, output: *mut u16, size: u32) -> u32;
    }
    let mut input: Vec<u16> = path.encode_utf16().collect();
    if input.contains(&0) {
        return vec![];
    }
    input.push(0);
    let mut result = Vec::new();
    for convert in [GetLongPathNameW as Convert, GetShortPathNameW as Convert] {
        // SAFETY: null output with zero size queries the required buffer length.
        let size = unsafe { convert(input.as_ptr(), std::ptr::null_mut(), 0) };
        if !(1..=32768).contains(&size) {
            continue;
        }
        let mut output = vec![0u16; size as usize];
        // SAFETY: null-terminated input and an output buffer of the queried capacity.
        let written = unsafe { convert(input.as_ptr(), output.as_mut_ptr(), size) };
        if written > 0
            && written < size
            && let Ok(value) = String::from_utf16(&output[..written as usize])
        {
            result.push(value);
        }
    }
    result
}
#[cfg(not(windows))]
fn windows_variants(_path: &str) -> Vec<String> {
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_keep_the_placeholder_and_failed_queries_keep_the_original() {
        let roots = with_variants(
            vec![
                ("USERPROFILE".into(), r"C:\Users\LONGPR~1".into()),
                ("TEMP".into(), r"C:\Temp".into()),
            ],
            |path| {
                if path.ends_with("LONGPR~1") {
                    vec![r"C:\Users\Long Profile".into(), r"c:\users\longpr~1".into()]
                } else {
                    vec![]
                }
            },
        );
        assert_eq!(roots.len(), 3);
        assert!(
            roots
                .iter()
                .any(|r| r.name == "USERPROFILE" && r.path == r"C:\Users\Long Profile")
        );
        assert!(
            roots
                .iter()
                .any(|r| r.name == "TEMP" && r.path == r"C:\Temp")
        );
    }
}
