fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::hash::{Hash, Hasher};
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let root = manifest
        .parent()
        .and_then(std::path::Path::parent)
        .ok_or("workspace root missing")?;
    let source = std::env::var_os("JXL_SOURCE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join(".deps/libjxl"));
    if !source.join("CMakeLists.txt").is_file() {
        return Err("libjxl source missing: run powershell -File scripts/setup-libjxl.ps1".into());
    }
    // Keep MSBuild's CMakeScratch tracking logs below Windows MAX_PATH. A
    // target-triple Cargo directory in this worktree otherwise exceeds it.
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hash);
    std::env::var("TARGET")?.hash(&mut hash);
    let pathmap = std::env::var("CONVERTINE_NATIVE_PATHMAP").unwrap_or_default();
    if !pathmap.is_empty() {
        pathmap.hash(&mut hash);
    }
    let native = root
        .join(".deps/native")
        .join(format!("{:08x}", hash.finish() as u32));
    std::fs::create_dir_all(&native)?;
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(native.join("build.lock"))?;
    fs2::FileExt::lock_exclusive(&lock)?;
    let dst = cmake::Config::new(source)
        .out_dir(&native)
        .profile("Release")
        // MSVC's deterministic path maps must not rewrite a Debug probe's PDB
        // output location. Probe with the same no-PDB Release configuration.
        .define("CMAKE_TRY_COMPILE_CONFIGURATION", "Release")
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        .define("BUILD_TESTING", "OFF")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("JPEGXL_ENABLE_TOOLS", "OFF")
        .define("JPEGXL_ENABLE_JPEGLI", "OFF")
        .define("JPEGXL_ENABLE_DOXYGEN", "OFF")
        .define("JPEGXL_ENABLE_MANPAGES", "OFF")
        .define("JPEGXL_ENABLE_BENCHMARK", "OFF")
        .define("JPEGXL_ENABLE_EXAMPLES", "OFF")
        .define("JPEGXL_ENABLE_JNI", "OFF")
        .define("JPEGXL_ENABLE_SJPEG", "OFF")
        .define("JPEGXL_ENABLE_OPENEXR", "OFF")
        .define("JPEGXL_BUNDLE_LIBPNG", "OFF")
        .define("CMAKE_MSVC_RUNTIME_LIBRARY", "MultiThreadedDLL")
        // The native cache is shared by Rust debug/release builds. Keep global
        // cc-derived flags stable so switching Rust profiles does not rebuild it.
        .define("CMAKE_C_FLAGS", format!("/nologo /MD {pathmap}").trim())
        .define("CMAKE_CXX_FLAGS", format!("/nologo /MD {pathmap}").trim())
        .define("CMAKE_ASM_FLAGS", "")
        .define("CMAKE_ASM_FLAGS_RELEASE", "")
        // cmake's Rust helper propagates cc flags into the VS Release config.
        // profile("Release") alone does not retain CMake's default /O2 flags.
        .define("CMAKE_C_FLAGS_RELEASE", "/O2 /Ob2 /DNDEBUG")
        .define("CMAKE_CXX_FLAGS_RELEASE", "/O2 /Ob2 /DNDEBUG /EHsc")
        .build();
    println!(
        "cargo:rustc-link-search=native={}",
        dst.join("lib").display()
    );
    for lib in [
        "jxl",
        "jxl_cms",
        "jxl_threads",
        "hwy",
        "brotlidec",
        "brotlienc",
        "brotlicommon",
    ] {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    cc::Build::new()
        .cpp(true)
        .define("JXL_STATIC_DEFINE", None)
        .define("JXL_THREADS_STATIC_DEFINE", None)
        .file("src/jxl_bridge.cpp")
        .include(dst.join("include"))
        .flag_if_supported("/std:c++17")
        .compile("convertine_jxl_bridge");
    println!("cargo:rerun-if-changed=src/jxl_bridge.cpp");
    println!("cargo:rerun-if-env-changed=JXL_SOURCE_DIR");
    println!("cargo:rerun-if-env-changed=CONVERTINE_NATIVE_PATHMAP");
    Ok(())
}
