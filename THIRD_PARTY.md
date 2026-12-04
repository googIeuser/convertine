# Third-party engines and dependencies

No GPL conversion wrapper or GPL executable is linked or bundled. Versions below are resolved in Cargo.lock / ui/package-lock.json. Native image engines are built into the binary. Conversion engines are not bundled: on first start the app downloads pinned, SHA-256-verified builds of the missing ones for the current user, and their original copyright/license notices are retained.

| Engine / dependency | Version | License | Role |
|---|---|---|---|
| libjxl | 0.12.0 | BSD-3-Clause | JPEG reconstruction, pixel-lossless/lossy JXL, decode |
| Highway (libjxl bundled) | 1.2.0 | Apache-2.0 OR BSD-3-Clause | SIMD dispatch |
| Brotli (libjxl bundled) | 1.2.0 | MIT | JPEG reconstruction metadata / entropy |
| skcms (libjxl bundled) | source pinned by bootstrap SHA-256 | BSD-3-Clause | sRGB color conversion |
| image | 0.25.10 | MIT OR Apache-2.0 | PNG/JPEG/WebP decode, PNG/JPEG encode |
| png | 0.18.1 | MIT OR Apache-2.0 | PNG codec |
| zune-jpeg / zune-core | see DEPENDENCY_LICENSES.md | MIT OR Apache-2.0 OR Zlib | JPEG decoder |
| libwebp-sys / libwebp | 0.14.4 / 1.6.0 | MIT (wrapper), BSD-3-Clause (libwebp) | Vendored libwebp codec; pregenerated bindings, no clang |
| lopdf | 0.38.0 | MIT | PDF construction and re-open verification |
| rusqlite | 0.38.0 | MIT | SQLite queue |
| libsqlite3-sys | 0.36.0 | MIT (wrapper), public domain (SQLite) | Bundled SQLite |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | Reconstruction SHA-256 |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | Same-directory temporary output / atomic persist |
| fs2 | 0.4.3 | MIT OR Apache-2.0 | Free disk space |
| serde / serde_json | locked | MIT OR Apache-2.0 | IPC / persisted requests |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | Typed errors |
| tracing / tracing-subscriber | locked | MIT | Logging |
| walkdir | 2.5.0 | MIT OR Unlicense | Bounded folder scan |
| clap | locked | MIT OR Apache-2.0 | CLI parser |
| ctrlc | 3.5.2 | MIT OR Apache-2.0 | Cooperative CLI cancellation |
| Tauri / tauri-build | 2.12.5 / locked | MIT OR Apache-2.0 | Windows desktop shell |
| tauri-plugin-dialog / opener | 2.8.4 / 2.7.2 | MIT OR Apache-2.0 | Native picker / open output |
| Tokio | locked | MIT | Semaphore; CPU work runs on blocking/std workers |
| Google Sans Flex (Fontsource variable) | 5.3.2 | OFL-1.1 | Offline Latin and Latin Extended UI font |
| Material Color Utilities | 0.3.0 | Apache-2.0 | Runtime Material 3 tonal color schemes |
| React / React DOM | npm lock | MIT | UI |
| Radix UI Select / Collapsible | npm lock | MIT | Accessible controls |
| TanStack React Virtual | npm lock | MIT | Virtual list |
| lucide-react | npm lock | ISC | UI icons |
| Tailwind CSS | npm lock | MIT | CSS build |
| Vite / Vitest / TypeScript | npm lock | MIT / MIT / Apache-2.0 | Development tools |
| jsdom | npm lock | MIT | Development-only DOM/event regression tests; not bundled into the app |
| Prettier | npm lock | MIT | UI formatting |
| CMake / cc Rust build helpers | Cargo lock | MIT OR Apache-2.0 | Native compilation |

`scripts/setup-libjxl.ps1` obtains libjxl's source subtree from the MIT/Apache `jxl-sys` source distribution; its bindgen wrapper is **not** built. SHA-256: `53d9dea46fcfe008171890ea7ae0e0a30343f2907c2288ccda6a575ff2009c42`. Native licenses are copied under `LICENSES/`; complete fetched source notices also remain in `.deps/libjxl` and Cargo registry cache. The `jpegxl-rs` and `jpegxl-sys` GPL crates were examined only, and do not appear in Cargo.lock.

Full locked Rust and npm manifest licenses: [DEPENDENCY_LICENSES.md](DEPENDENCY_LICENSES.md). Regenerate with `python scripts/licenses.py` after fetching dependencies. Registry manifest declarations do not replace original upstream notices. Windows WebView2 and MSVC runtime are platform components, not converter engines.

Development-only GUI test tooling: tauri-driver 2.1.0 (MIT OR Apache-2.0), Microsoft Edge WebDriver 157.0.4341.42 (Microsoft signed distribution; downloaded from Microsoft, not bundled), pypdf 7.0.0 (BSD-3-Clause; test parser, not bundled). libjxl thread runner is part of the same BSD-3-Clause libjxl 0.12.0 build.


## Phase 2 external-engine foundation

Engines are not bundled in the Convertine installer. On first start the app downloads the pinned engines that are missing, for the current user; setup says so, Settings → Engines lists each engine with its license, and the CLI installer still requires license acknowledgement. Managed FFmpeg is a GPL-3.0-or-later **separate process**, including its private shared DLLs in its managed engine folder; Convertine does not link those DLLs. PATH FFmpeg licensing is inferred from its build configuration (`--enable-gpl`, `--enable-version3`, `--enable-nonfree`), with the full build's notices authoritative. An installed LibreOffice or Pandoc is used when found; otherwise the managed build is downloaded. The official LibreOffice MSI is unpacked per user as an administrative image (`msiexec /a`); no system installation is performed.

| Dependency / tool | Version | License / treatment |
|---|---|---|
| windows-sys | 0.61.2 | MIT OR Apache-2.0; Windows Job Objects and suspended-process admission |
| reqwest | 0.12.28 | MIT OR Apache-2.0; optional explicit HTTPS download, Windows native TLS/SChannel |
| native-tls / schannel | 0.2.18 / 0.1.30 | MIT OR Apache-2.0 / MIT; Windows TLS |
| zip | 9.5.0 | MIT; bounded installer ZIP parsing |
| tar | 0.4.46 | MIT OR Apache-2.0; bounded installer TGZ parsing |
| flate2 | 1.1.11 | MIT OR Apache-2.0; decompression |
| Managed FFmpeg | 9.0.2 Gyan full shared | GPL-3.0-or-later; opt-in external process only, not bundled |
| Managed PDFium | 159.0.8138.0 (chromium/8138), no V8 | PDFium BSD-3-Clause and package third-party notices; build/packaging scripts MIT. Preserve package licenses. Not bundled |
| Managed LibreOffice | 26.8.3 official x86-64 MSI, unpacked per user | MPL-2.0 / LGPL-3.0-or-later; unmodified separate process, upstream notices kept in its folder. Not bundled |
| Pandoc | installed version, if any | GPL-2.0-or-later; separate process, official install link only |

### Filee reference and adapted pin

The FFmpeg 9.0.2 Windows shared ZIP pin (URL, SHA-256, byte count) in `crates/core/src/external/install.rs` is adapted from [KnifeLemon/Filee engines.json](https://github.com/KnifeLemon/Filee/blob/9a593de37e388758600e878de134557dcb8fd7f4/src/Filee.Engines/Infrastructure/engines.json), MIT. The matching source comment identifies the adaptation. Its hash and size were independently re-verified against [Gyan's release asset](https://github.com/GyanD/codexffmpeg/releases/tag/9.0.2) via the official GitHub API. No Filee UI, branding or visual identity is used. The reference checkout/data remain under ignored `.deps/ref/filee`.

Copyright (c) 2026 Myeonggu Kim (KnifeLemon) and Filee contributors

The complete required MIT permission/disclaimer is retained in [LICENSES/Filee-MIT.txt](LICENSES/Filee-MIT.txt). Convertine's own code remains MIT OR Apache-2.0; the attributed pin remains subject to its MIT notice.

The independently pinned [PDFium binary release](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium/8138) uses the published GitHub asset SHA-256 digest. The PDFium binary packager's repository is MIT (rather than assuming Apache from the name of a Rust binding). Actual PDFium and its bundled dependencies have their own notices, retained with the extracted package. PDFium is loaded dynamically through the permissively licensed pdfium-render binding. The DLL is optional and is never bundled.


## Phase 2 conversion libraries and font

| Dependency | Locked version | License | Role |
|---|---|---|---|
| pdfium-render | 0.9.5 | MIT OR Apache-2.0 | Dynamically loaded PDFium API; no PDFium binary linked/bundled |
| tiff | 0.11.3 | MIT | TIFF codec through image |
| sevenz-rust2 | 0.25.0 | Apache-2.0 | Pure Rust 7Z, LZMA/LZMA2; no bundled 7-Zip executable |
| lzma-rust2 | 0.25.0 | Apache-2.0 | Pure Rust TAR.XZ / 7Z compression |
| csv / csv-core | 1.4.0 / 0.1.13 | Unlicense OR MIT | Streaming CSV / TSV |
| serde_yaml_ng / unsafe-libyaml | 0.10.0 / 0.2.11 | MIT | YAML parser / writer |
| toml | 1.2.1+spec-1.1.0 | MIT OR Apache-2.0 | TOML representability checks / serializer |
| quick-xml | 0.42.0 | MIT | XML parsing; DTD/external entities rejected |
| calamine | 0.38.0 | MIT | XLSX streaming cells reader |
| rust_xlsxwriter | 0.102.0 | MIT OR Apache-2.0 | XLSX constant-memory writer |
| cfb | 0.14.0 | MIT | OLE Word document signature probe |
| pulldown-cmark | 0.13.6 | MIT | Markdown output parser |
| html5gum | 0.8.4 | MIT | HTML output tokenizer |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | Embedded font glyph metrics / coverage |
| Noto Sans Regular | Noto hinted TTF snapshot, SHA below | SIL OFL-1.1 | Embedded Unicode/Turkish TXT→PDF font |
| base64 | 0.22.1 | MIT OR Apache-2.0 | Bounded local thumbnail IPC |

Noto Sans comes from [notofonts/noto-fonts](https://github.com/notofonts/noto-fonts/tree/main/hinted/ttf/NotoSans), not a system font. Original font and OFL notice: `assets/fonts/NotoSans-Regular.ttf` and `assets/fonts/OFL.txt`. Font SHA-256: `b85c38ecea8a7cfb39c24e395a4007474fa5a4fc864f6ee33309eb4948d232d5`; original OFL file SHA-256: `0dab92d0544f7b233403f14b84a663bdbfa746982eda629e7f4f9ffe1b036feb`. The font is embedded without modification; its OFL text is also shipped under `LICENSES/Noto-Sans-OFL.txt` in the installer. Unsupported glyphs produce a clear error instead of replacement glyphs.

Media adapters construct explicit argv for separate FFmpeg/FFprobe processes; GPL shared FFmpeg DLLs remain private to an opt-in engine installation and are never loaded by Convertine. LibreOffice/Pandoc adapters additionally passed the TEMP-only official-distribution matrix in scripts/test_office.py (26.2.6 / 3.13); neither tool is left installed. Untested document routes remain identified in README. PDFium's downloaded package includes its own third-party notices; the managed installer preserves them.

## Phase 3 and review dependencies

| Dependency | Version | License | Use |
|---|---|---|---|
| notify / notify-types | 8.2.2 / 2.3.0 | CC0-1.0 / MIT OR Apache-2.0 | Explicitly enabled recursive Windows folder notifications |
| winreg | 0.55.0 | MIT | Per-user classic Explorer verb; unit tests use an in-memory registry |
| tauri-plugin-single-instance | 2.5.5 | MIT OR Apache-2.0 | Forward context selections to one desktop instance |
| tauri-plugin-global-shortcut | 2.4.1 | MIT OR Apache-2.0 | Optional, off-by-default quick-panel shortcut |
| global-hotkey / keyboard-types | 0.8.0 / 0.7.0 | MIT OR Apache-2.0 | Windows shortcut backend |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | CSV and TXT fallback decoding |

Exact resolved versions/licenses (including Tokio cancellation support) are generated in DEPENDENCY_LICENSES.md. No extra executable/DLL is bundled for Phase 3. The global SSIM calculation and classic registry verb are implemented locally. Filee's IExplorerCommand C source was studied for architecture only; no source was ported, and no Filee visual design/branding is used. Its previously adapted engine pins and required MIT notice remain identified above.

Official TEMP Office validation uses LibreOffice 26.2.6 (MPL-2.0 / LGPL-3.0+ distribution notices, separate process) and Pandoc 3.13 (GPL-2.0-or-later, separate process). They are never linked or bundled. The LibreOffice test pin is adapted from Filee's MIT engine data and independently checked against Document Foundation's published `.msi.sha256`; the source comment identifies it. Pandoc's pin is checked against the official jgm/pandoc release asset digest. Archives may be cached only under ignored `.deps/`; managed installations are temporary and removed after testing.


## Phase 4 packaging decision

The desktop/CLI binaries statically include BSD libjxl 0.12.0 (Highway, Brotli, skcms), BSD libwebp 1.6.0, zlib-compatible image/compression code, bundled SQLite, pure Rust PDF/archive/data engines, and OFL Noto Sans for native Unicode text PDF. Tauri/WebView2 is the desktop host; WebView2 is a Windows prerequisite/bootstrap prerequisite, not a GPL codec. ZIP/7Z/TAR/XZ support is Rust code, not a bundled 7-Zip executable. See DEPENDENCY_LICENSES.md for resolved transitive licenses.

FFmpeg/FFprobe, PDFium, LibreOffice and Pandoc are **not** inside the installer or portable ZIP. FFmpeg, PDFium, LibreOffice, Pandoc, LibreDWG and the HEIC decoder are hash-verified managed downloads installed for the current user on first start. GPL FFmpeg and GPL Pandoc run as separate processes, never as linked libraries. PDFium's dynamic DLL and its own notices are separate optional engine files. LibreOffice's MPL/LGPL distribution is the unmodified official build in its own engine folder. No Ghostscript, calibre, GPL JPEG XL wrapper, or updater engine is bundled.

New distribution dependencies: tauri-plugin-notification 2.8.0 (MIT OR Apache-2.0), notify-rust 4.19.0 (MIT OR Apache-2.0), tauri-winrt-notification 0.8.1 (MIT OR Apache-2.0), tracing-serde 0.2.0 (MIT). Tray support is a Tauri feature, using tray-icon 0.25.1 (MIT OR Apache-2.0), already included through Tauri's dependency graph. Development-only ctor 0.6.3 / dtor 0.1.1 (Apache-2.0 OR MIT) isolate all Rust test engine/settings defaults before test threads start. Development-only psutil 7.2.2 (BSD-3-Clause) samples stress-test process memory; it is not shipped.

No signing keys are generated. License/copyright notices of upstream components remain required. The installer license page includes both project license alternatives and this third-party summary; complete notices accompany both distributions.

The native codec archives are statically linked, while the executable's Microsoft C/C++ runtime remains dynamic: `dumpbin /DEPENDENTS` reports MSVCP140.dll, VCRUNTIME140.dll and VCRUNTIME140_1.dll. These Microsoft system/runtime components and WebView2 are prerequisites, not redistributed in these packages. Microsoft documents the supported x64 v14 runtime and its separate license at https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170 (official Microsoft documentation reviewed on 2026-11-10). No eligibility to redistribute proprietary runtime files is assumed.

Full locked Rust/frontend notice texts are collected offline by scripts/collect_notices.py into LICENSES/RUST-NOTICES.txt and FRONTEND-NOTICES.txt. Crates whose published package omitted notices use original upstream texts from their `.cargo_vcs_info` commit; the optional development fetch script records those exact sources. The dev-only old difflib package has no VCS metadata, so its retrieved current upstream license is labeled as such. Unmodified MPL-2.0 selectors 0.38.0 source is supplied in LICENSES/sources with the MPL text; its original source headers remain intact. libwebp-sys declares MIT without a standalone notice, so its wrapper source/Cargo declaration, standard MIT permission text and separate native libwebp BSD notices are preserved. No copyright holder/year is invented. Noto Sans's OFL accompanies both installer and portable packages.


## MPL-2.0 source availability

The following unmodified MPL-2.0 packages are included through the locked dependency graph. Corresponding source for each exact distributed version is available from the official crates.io source archive; the original repository and license notices are retained. Convertine does not modify these MPL-covered source files. The full MPL-2.0 text is in `LICENSES/MPL-2.0.txt`.

| Package | Exact source archive | Original repository |
|---|---|---|
| cssparser 0.37.0 | https://crates.io/api/v1/crates/cssparser/0.37.0/download | https://github.com/servo/rust-cssparser |
| dtoa-short 0.3.5 | https://crates.io/api/v1/crates/dtoa-short/0.3.5/download | https://github.com/upsuper/dtoa-short |
| option-ext 0.2.0 | https://crates.io/api/v1/crates/option-ext/0.2.0/download | https://github.com/soc/option-ext.git |

The existing selectors 0.38.0 source archive remains under `LICENSES/sources/`. License/source availability applies to the MPL-covered files, without changing Convertine's MIT OR Apache-2.0 licensing.

The NSIS template under `LICENSES/tauri-bundler/` is adapted from the official Tauri CLI 2.12.4 template, MIT OR Apache-2.0: https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.12.4/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi . The sole template adaptation moves the custom-hook include after Welcome/License; original upstream license texts accompany it. A developer's installed 7-Zip-compatible CLI is used only to inspect NSIS packages offline for the release privacy gate; it is not shipped with Convertine.

## 0.2 photo, CAD and update dependencies

The local worker ships with the official [CPython 3.13.17 Windows embeddable distribution](https://www.python.org/ftp/python/3.13.17/) and pinned Windows wheels from PyPI. The runtime keeps the Python license and the wheels' bundled notices and metadata. Exact wheel versions and digests are recorded in `scripts/specialty-requirements.txt`. Main packages are Pillow (MIT-CMU), ezdxf (MIT), Matplotlib (PSF-based), NumPy (BSD-3-Clause), and rawpy (MIT) with LibRaw 0.22.2 (LGPL-2.1-or-later or CDDL-1.0). Corresponding source and build files are available through the [rawpy release](https://github.com/letmaik/rawpy/tree/v0.28.0) and [LibRaw release](https://github.com/LibRaw/LibRaw/tree/0.22.2).

[LibreDWG](https://github.com/LibreDWG/libredwg/releases/tag/0.15) (GPL-3.0-or-later) and [pillow-heif](https://pypi.org/project/pillow-heif/1.9.0/) (BSD-3-Clause, with LGPL/GPL HEVC dependencies) are downloaded separately from upstream with pinned hashes. The CAD and photo adapters execute as child processes.

The Windows installer provisions WebView2 through Tauri and retrieves the Microsoft Visual C++ runtime from Microsoft's download server if needed. The app downloads and verifies the official LibreOffice MSI and unpacks it for the current user; setup does not run it. The update client uses [tauri-plugin-updater](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/updater) (MIT OR Apache-2.0) and verifies the signature and its bound version before launching an installer.
