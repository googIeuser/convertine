# Convertine technical reference

**English** | [Türkçe](TECHNICAL.tr.md)

Build details, verified limits, CLI reference and troubleshooting. For a short overview see the [README](../README.md).

## Build and run

Rust stable MSVC, VS 2022 C++ Build Tools, Windows SDK, CMake, Node/npm, WebView2 and cargo-tauri 2 are required. Clang/Ninja/NASM are not required. The pinned BSD libjxl C++ source is built with MSVC `/O2`; no GPL jpegxl-rs wrapper is linked.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libjxl.ps1
cd ui
npm install
npm run build
npx tsc --noEmit
npm test
npm run format:check
cd ..
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python -X utf8 scripts/release_build.py cargo build --release -p convertine-cli
cargo tauri dev --target x86_64-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1
```

CLI: `target/release/convertine.exe`. Desktop: `target/x86_64-pc-windows-msvc/release/convertine.exe`. NSIS: `target/x86_64-pc-windows-msvc/release/bundle/nsis/Convertine_0.1.0_x64-setup.exe`. The explicit desktop target prevents the desktop binary from replacing the CLI. `scripts/build-desktop.ps1 -DebugBuild -NoBundle` creates a runnable debug EXE.

## Verified features and limits

| Area | Implemented / verification | Limits or unavailable features |
|---|---|---|
| Images | PNG/JPEG/WebP/JXL/TIFF; JPEG reconstruction SHA-256, pixel-lossless 8/16-bit JXL including alpha, lossy JXL, lossy/lossless WebP; re-decode every output | Static images, single-page TIFF; no AVIF encoder, HDR/CMYK/animation rejected |
| Image PDF | Ordered multi-image PDF, DPI page sizes; JPEG DCT passthrough with EXIF page transform; re-open pages | Transparency flattened white; ICC rendering inside PDF is not managed |
| Video/audio | FFprobe JSON; compatible remux or transcode; MP4/MOV/MKV/AVI/WebM/WMV/FLV/MPEG/TS/GIF, MP3/WAV/FLAC/AAC/M4A/ALAC/OGG/OPUS/AIFF/WMA; audio extraction and PNG/JPEG frames | Only available muxers/encoders are offered; hardware encoders require a successful real 1-frame test; HDR tone mapping and advanced editing are not implemented |
| Media verification | Re-probe streams/codec/dimensions/duration; integer lossless audio decoded PCM MD5 equality, including selected streams; real FFmpeg progress; cancel kills Windows process tree | Lossy→lossless does not recover information; duration tolerance min(0.3s + 0.05%, 2s); packet/frame counts required when duration is unknown; at most 10,000 frames |
| PDF tools | Merge, split, select/reorder (duplicates allowed), rotate; lopdf re-open/count/content checks; CLI + GUI | Document-level bookmarks/signatures/forms/attachments are not preserved; encrypted PDFs unsupported; no PDF compression/OCR |
| PDFium | PDF→PNG/JPEG/TIFF page folders, selected page ranges/DPI; PDF→UTF-8 TXT; real TEMP-installed DLL test | Optional DLL, never bundled; missing DLL hides render/text targets with an engine status/reason; extraction is not OCR |
| Archives | Pure Rust ZIP/7Z/TAR/TAR.GZ/TAR.XZ/GZIP; repack, folder ZIP/7Z, atomic extract; reopen/SHA-256 comparison | Rejects unsafe paths, device names/ADS, duplicate case names, bombs; skips links/special entries with warning. Bounded PAX path/linkpath supported; encrypted archives unsupported. GZIP target requires exactly one file; extracts its header filename or archive stem |
| Data | CSV↔JSON, JSON↔YAML, JSON/YAML↔TOML, XML→JSON, CSV↔XLSX, TSV↔CSV; parsed round trips | Direct pairs only; CSV UTF-8/UTF-16 BOM or heuristic Windows-1254/1252, comma/semicolon/tab sniffing (chosen encoding/delimiter reported). CSV strings/unique headers, nested JSON reject/flatten/json_cells; TOML rejects null/non-object root. XML attributes `@name`, text `#text`; ordering/comments lost. XLSX selected sheet values, formulas/styles lost |
| Documents | Native UTF-8 TXT→PDF embeds OFL Noto Sans, verifies Turkish Unicode by extraction | Font glyph coverage, no complex shaping; 8 MiB / 1,000 pages |
| External documents | LibreOffice/Pandoc adapters and argv tests, isolated profile, timeout, macros disabled in profile, explicit sandbox for Pandoc; graph uses only detected tools | **Real TEMP-only LibreOffice 26.2.6 / Pandoc 3.13 matrix passed:** MD→DOCX, DOCX→PDF/ODT/Markdown, ODT→DOCX, HTML→PDF; remote-image beacon received zero requests. Tools are not left installed. Other routes require engines and remain unverified. DOC/DOCX/ODT/RTF/PPTX/XLSX/PDF and Markdown/HTML routes require those engines. PDF→DOCX layout fidelity not guaranteed |
| Metadata | Optional ICC/EXIF keep/strip for PNG/JPEG/WebP/JXL pixel paths, TIFF ICC; normalize EXIF orientation; verify metadata | TIFF EXIF and XMP preservation not implemented. Reconstruction keeps original JPEG bytes; stripping requires pixel mode. JXL's required color description can still synthesize an sRGB ICC on decode |
| Preview | Real image/video/PDF thumbnails, media details, before/after + slider; 128 MiB / 512-file disk LRU | PDF needs PDFium; unsupported formats show a reason. No audio artwork/waveform |
| Desktop/queue | TR/EN UI, themes/accent, virtual list, streamed inspection, SQLite recovery, paging, pause/cancel/retry, actual progress | Opt-in persistent profiles/watch rules, classic HKCU Explorer menu, independent always-on-top quick panel; optional global shortcut is off by default. Windows 11 modern menu is not implemented |
| Distribution | Per-user NSIS and portable desktop + CLI; real silent install, release launch, two silent uninstalls, Explorer opt-out; driver-free portable WebView profile and unchanged Convertine registry | Unsigned; WebView2 and Visual C++ v14 x64 prerequisites; no clean-machine validation |
| Stability | Rust/UI regression tests; full GUI + independent quick smoke; disk-full injection, killed-process recovery, 5.258 GiB / 2,010-file CLI and queue stress; redacted report ZIP reopened in release | Synthetic compressible stress data; OS toast display/sign-in startup and live update-check response not end-to-end verified |

Latest distribution/stability evidence: [docs/PHASE4.md](PHASE4.md). Previous review and Phase 3 evidence: [docs/PHASE3.md](PHASE3.md). Previous Phase 2 evidence: [docs/PHASE2.md](PHASE2.md). Raw measurements are kept locally under ignored `.deps/reports/`; they are not committed or shipped.

## CLI examples

```powershell
convertine profiles list
convertine profiles export -o profiles.json
convertine profiles import profiles.json
convertine convert photo.jpg --profile "Fotoğraf Arşivleme"
convertine formats photo.jpg --json
convertine convert photo.jpg --to jxl --jxl-mode reconstruction
convertine convert photo.jpg --to jxl --jxl-mode pixel-lossless --effort 7
convertine convert image.png --to jxl --lossless
convertine convert image.png --to webp --quality 85 --strip-metadata
convertine verify-jxl photo.jpg --json
convertine pdf second.jpg first.png --dpi 96 --output out
convertine convert movie.mov --to mp4 --media-mode remux --output out
convertine convert video.mkv --to mp4 --media-mode transcode --codec h264 --crf 23 --resolution 1280x720 --fps 30
convertine convert sound.wav --to flac
convertine convert video.mp4 --to mp3 --audio-stream 1 --audio-bitrate 192
convertine convert video.mp4 --to frames --frame-interval 2 --frames-jpeg
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine pdf select combined.pdf --pages 3,1-2 -o selected.pdf
convertine pdf rotate combined.pdf --pages 2 --degrees 90 -o rotated.pdf
convertine pdf split combined.pdf -o pages
convertine convert combined.pdf --to png --pages 1-3 --dpi 144
convertine convert folder --to 7z --output archives
convertine convert input.zip --to 7z --output archives
convertine extract input.zip --output extracted
convertine convert table.csv --to xlsx
convertine convert nested.json --to csv --nested flatten
convertine convert book.xlsx --to csv --sheet Sheet1
convertine convert text.txt --to pdf
convertine batch inputs --to png --recursive --jobs 2 --output outputs
convertine engines list --json
convertine engines info ffmpeg --json
convertine engines install ffmpeg --accept-license
convertine engines install pdfium --accept-license
```

Use `--help` for codec, CRF/bitrate, sample rate/channels, loudness, metadata and frame options. `--json` is global; errors go to stderr. Default output: `Convertine Output` beside the source; conflict `rename` (also `skip`/`overwrite`). Directory outputs reject nonempty overwrite to preserve atomic publication. Sources are never overwritten. Batch scans exclude output folders and hidden/system files. Unsupported inputs are counted and skipped (exit 0 if the remaining jobs succeed); conversion failures return exit 5. SQLite runs from app data; CLI batch uses a temporary database.

| Exit | Meaning |
|---|---|
| 0 | Success / requested skip |
| 2 | Usage / invalid option |
| 3 | Unsupported pair / missing engine |
| 4 | Corrupt input / resource limit / verification failure |
| 5 | Partial batch failure |
| 6 | File / disk / SQLite error |
| 7 | Cancelled |

Resource bounds: configurable image decoded-memory budget via `CONVERTINE_MEMORY_MIB` (16–4096 MiB, default 1024 MiB), 512 MiB native image/PDF input, 128 GiB media/archive input, 64 MiB structured text; CSV streaming records 1 MiB, 16,384 columns, 10M records; XLSX expanded XML 256 MiB and 5M output cells. Archive defaults: 8 GiB total, 2 GiB/entry, 100K entries, ratio 1000 only after 64 MiB (custom stricter policies still apply); fresh-output verification retains absolute limits. Worker/JXL threads share CPU admission; one heavy video job at a time. Optional engines resolve from managed app data, then absolute PATH entries, then default Office/Pandoc install directories/LibreOffice registry. Empty/relative PATH entries are ignored; override only for tests/portable use with `CONVERTINE_ENGINES_DIR`.

## Validation and licensing

```powershell
python -X utf8 scripts/validate_phase4.py rust ui gui quick bundle portable gate licenses
# Explicit real installer test (see warning below):
python -X utf8 scripts/validate_phase4.py distribution
# Optional real external-engine/performance/stress runs:
python -X utf8 scripts/validate_phase4.py pdfium office perf stress
```

**Installer-test warning:** `distribution` performs a real current-user install and writes HKCU Explorer/uninstall/preferences keys. It launches the installed EXE, reinstalls to test saved choices, and silently uninstalls. It uses TEMP application data, snapshots/restores owned state/shortcuts, and refuses an existing installation or existing Convertine keys/startup preference. This is not a read-only test.

The PDFium test installs only in an automatically deleted TEMP directory. GUI smoke uses official Tauri WebDriver and a matching Microsoft Edge driver (`scripts/setup-webdriver.ps1`); the file-selection hook exists only in the explicitly flagged debug smoke build and is absent from normal release. Tests generate small fixtures instead of committing media archives. Performance guard uses generated 12/48 MP inputs and stage traces.

Convertine: MIT OR Apache-2.0. Native codecs and pure Rust libraries use permissive licenses. Optional GPL FFmpeg/Pandoc run as separate processes and are never bundled/linked. Filee's adapted installer pin is attributed under MIT; no Filee UI/branding is copied. See [THIRD_PARTY.md](../THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](../DEPENDENCY_LICENSES.md), and `LICENSES/`.

## Profiles, automation and quick conversion

Profiles store source-type filters, target/settings, output folder, safe `{stem}` / `{format}` filename templates and conflict policy in `settings.sqlite` beside the app queue. Built-ins are read-only; save a named copy to customize. The GUI profile form saves the current Convert settings/output/conflict policy. Available profile actions and recommendations are checked against detected file types and the engine registry. AVIF is explicitly unavailable (no encoder). CLI `--profile` uses all saved settings; `--output` may override the saved output directory. Do not combine `--to` with `--profile`; tuning flags apply to `--to` conversions. Export/import transfers user profiles only (1 MiB / 1,000 profiles). `CONVERTINE_SETTINGS_DB` overrides the settings DB for portable/testing use.

Folder rules are created disabled. Enabling a rule explicitly scans existing files, then watches recursively while Convertine runs. The profile must specify an output directory different from the watched root. Two seconds of stable size/mtime plus a successful exclusive open are required. Output folders, known queue outputs and `.convertine-*` files are ignored. SHA-256 content keys and queued jobs are committed together in SQLite, preventing repeat jobs across restarts. Disabling stops new submissions; already queued jobs remain controllable on Queue. Activity is bounded to 10,000 events. Failed jobs can be retried in Queue. There is no Windows service or off-app watcher.

The NSIS installer registers a per-user classic file context verb; Settings can remove/restore it. Windows 11 exposes it under **Show more options**. The modern sparse-package/IExplorerCommand approach was studied but is not implemented. `convertine.exe --quick "C:\path\photo.png"` starts only the visible quick panel (main window hidden), or sends files to the existing instance. The quick panel stays on top, uses real registry targets/profiles, and displays queue progress. An optional user-configurable global shortcut can be registered in Settings; empty means disabled. No shortcut is registered by default.

Compression analysis encodes and re-decodes a maximum 512×512 8-bit sample as PNG, JPEG, WebP and JXL candidates; it reports actual sample byte sizes, sample decode + encode time (excluding verification/SSIM) and computed whole-sample global SSIM. Fully opaque images compare RGB; alpha is included otherwise. It does not predict full-image sizes or claim local-window SSIM/perceptual color accuracy. JPEG alpha flattening affects the metric.

Windows engine Job Objects default to 4 GiB total committed memory and 16 active processes. Configure `CONVERTINE_ENGINE_MEMORY_MIB` (64–32768) / `CONVERTINE_ENGINE_PROCESSES` (1–128). Cancellation is checked while downloading, probing, waiting for preview/PDF locks and between PDF pages; an in-process decoder/page call completes before cancellation is observed.


## Install, portable and desktop behavior

Run `Convertine_0.1.0_x64-setup.exe` as your normal user. It installs the desktop app, `cli/convertine.exe`, both user guides and full notices for the current user, without administrator rights. Read the MIT OR Apache-2.0 license and third-party notices. Explorer integration is checked by default and can be unchecked; the desktop shortcut is optional on the finish page. Silent installation supports `/S /NOEXPLORER /NODESKTOP /D=C:\path\Convertine` (`/D=` last). Uninstall removes Convertine registry entries and shortcuts. Settings/history are kept unless you select the uninstaller's remove-app-data checkbox.

Build a portable ZIP with `powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1`. Unpack the whole ZIP into a writable folder; run `convertine.exe`, or `cli/convertine.exe` in a terminal. Keep `portable.flag` beside the desktop EXE. Both use the adjacent `data/` directory, including the private WebView2 profile; no Explorer/startup registry integration is allowed. Do not run from inside the ZIP or a read-only folder. Optional engines also live under `data/engines/`.

Closing a window hides it while another window is visible. Opening Convertine again restores the main window. With no visible windows the process stays in the tray while conversions are queued/running, an enabled folder automation exists, or a global shortcut is enabled. The tooltip shows queue counts/progress. When jobs drain it exits unless another background feature needs it. The tray offers Open, Pause automations, and Quit. Quick Convert can start independently with `convertine.exe --quick "C:\photos\photo.jpg"`. More than 1,000 forwarded selections show a visible limit notice; clear the quick panel before another selection.

## Settings and troubleshooting

Settings offers Turkish/English UI, light/dark theme and accent, parallel jobs, CPU percentage, decoded-image memory budget, intermediate folder, hardware-encoder permission, codec quality/effort/metadata defaults, output folder, source-folder structure, conflict policy, history retention, startup and notification preferences. Save settings to persist them. Use the current conversion settings button to save all per-format options. Intermediate work may use the chosen folder; final partial files always stay in the destination for atomic publishing. CLI memory limits can be overridden with `CONVERTINE_MEMORY_MIB`; hardware encoders still require a successful real test. Desktop settings and CLI profiles share `settings.sqlite`; explicit CLI conversion flags retain their documented defaults.

Normal data is under `%APPDATA%\com.convertine.desktop`. `CONVERTINE_DATA_DIR` can isolate a run in an absolute folder; Explorer/startup changes are disabled with this override. Logs are local structured JSON, at most four files of 2 MiB. The local error-report button writes a ZIP to your chosen location: logs, app/engine versions and OS/architecture, without input contents, queue or profile databases. Paths, relative/bare file names and untrusted error fields are redacted by default, while technical codec/license descriptions are retained; including personal paths requires an explicit checkbox. Review reports before sharing them yourself. There is no telemetry or upload.

No automatic update checks or downloads run. **Check for updates** explicitly queries the GitHub Releases API for `googIeuser/convertine` and compares semantic versions. It shows “up to date” for the same/older release and offers a release-page link only for a newer release. Network/proxy/404 errors are shown; nothing is installed automatically. Release signing keys are not generated or included. For signed future releases, create and securely retain your own Windows code-signing certificate, sign EXE/NSIS artifacts in your release environment, and publish checksums/notices alongside them. Tauri updater signing would additionally require an externally managed private key and published public key before enabling that plugin; no updater plugin is enabled here.

If a target is absent, inspect Settings → Engines; optional codecs are never silently downloaded. A file can grow after lossless conversion. Unknown-duration media must have matching packet/frame counts, and dropped streams prevent an overall lossless claim. Busy automation files retry with backoff and a cap; toggle a rule after fixing a persistent lock. Offline folders re-arm automatically. Activity lists explain filter/output/duplicate/limit skips. Hashes are cached by path/size/mtime; replacing a file changes its identity. History defaults to 90 days / 20,000 terminal jobs; pending jobs are retained. Automation dedupe and output identity survive history pruning; dedupe expires with its rule.

Profile imports require a preview. Name collisions reject by default in CLI, or can be renamed; replacing profiles and accepting UNC/overwrite settings require explicit confirmation. Example: `convertine profiles import profiles.json --preview`, then `--collisions rename`; use `--collisions replace --confirm-risks` only after review. `--profile` cannot be combined with `--to` or `--conflict`; `--output` explicitly overrides a profile's folder, while codec/naming/conflict values come from the profile. `convertine batch input --to webp --recursive --keep-structure --output output` retains relative source folders.

Runtime prerequisite for **both** distributions: WebView2 and Microsoft's **Visual C++ v14 x64 Redistributable**, at least as recent as MSVC 14.44 used here. `dumpbin /DEPENDENTS` confirms MSVCP140, VCRUNTIME140 and VCRUNTIME140_1 imports. They are not bundled or downloaded automatically. Use [Microsoft's supported runtime download page](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170) if the machine lacks them. The Convertine installer itself is current-user/no-admin; a missing system runtime may require separate installation by the machine owner.


Saved settings are recoverable at startup: job/resource values are clamped to the current machine, an unusable intermediate directory is dropped, and malformed settings fall back to defaults. An in-app notice explains recovery; the previous JSON is kept in the private settings database. Saves still require valid settings. Hardware permission is enforced in core planning for GUI, profiles, automations and CLI alike. Optional completion notifications are aggregated once per drained batch.

Release builds must use `scripts/build-desktop.ps1` / `scripts/build-portable.ps1` (or `scripts/release_build.py` for the CLI), which remap Rust and native MSVC build paths. The release gate scans both encodings, compressed ZIP members, extracted NSIS payloads and the public Git candidate tree. An installed 7-Zip-compatible CLI is a developer prerequisite for offline NSIS inspection and is never bundled. Do not publish a direct, unmapped Cargo build.
