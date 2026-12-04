<img src="assets/logo.svg" width="56" height="56" alt="Convertine">

# Convertine

**English** | [Türkçe](README.tr.md)

Convertine is a file converter for Windows 10 and 11. It converts images, PDFs, video, audio, archives, data files and documents, one file or a whole folder at a time.

![Convertine home screen](docs/images/home.png)

## Download

Get the installer or the portable ZIP from [Releases](https://github.com/googIeuser/convertine/releases).

- **Installer** (`Convertine_<version>_x64-setup.exe`): installs for the current user and can add the Explorer right-click menu. Setup installs missing WebView2 and Visual C++ runtimes; there are no engine choices to make. Internet access is required and Windows may ask for administrator permission for those runtimes.
- **Portable** (`Convertine_<version>_windows-x64-portable.zip`): extract the whole ZIP into a writable folder and run `convertine.exe`. Settings and history are kept in the `data` folder next to it.

Both need [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) (already part of Windows 11) and the [Microsoft Visual C++ x64 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170).

The packages are not code-signed yet, so Windows SmartScreen may show a warning the first time you run them.

## What it converts

| Type | Formats |
|---|---|
| Images | PNG, JPEG, WebP, JPEG XL, TIFF; several images into one PDF |
| Photography | Camera RAW (DNG, CR2, CR3, NEF, ARW, RAF and others), flattened PSD, HEIC/HEIF, AVIF, BMP and TGA to JPEG, PNG, TIFF, WebP, AVIF or BMP where supported |
| CAD | DWG → PDF/DXF and DXF → PDF. Exports 2D layouts or model space, fitted to A4 landscape. External references, plot styles and 3D rendering are omitted. |
| PDF | Merge, split, pick and reorder pages, rotate; pages to PNG, JPEG or TIFF and text extraction (needs PDFium) |
| Video | MP4, MOV, MKV, AVI, WebM, WMV, FLV, MPEG, TS, GIF; video frames as images (needs FFmpeg) |
| Audio | MP3, WAV, FLAC, AAC, M4A, ALAC, OGG, Opus, AIFF, WMA; audio from video (needs FFmpeg) |
| Archives | ZIP, 7Z, TAR, TAR.GZ, TAR.XZ, GZIP; pack a folder or extract an archive |
| Data | CSV, TSV, JSON, YAML, TOML, XLSX; XML to JSON |
| Documents | TXT to PDF built in; DOCX, ODT, RTF, PPTX, HTML and Markdown need LibreOffice or Pandoc |

Every output is opened and checked after conversion, and a file that fails the check is not saved. Source files are never modified. A lossless conversion can make a file larger; the real sizes before and after are shown.

Specialty photo paths export a single 8-bit image. RAW uses camera white balance and sRGB, with no transfer of the camera metadata. Animated images, HDR output, encrypted PDFs and archives, and OCR are unsupported.

## Features

- Queue with pause, cancel and retry, and progress for each file
- Before and after preview with file sizes
- Home screen with your last conversion and the conversions you use most
- Profiles that save a target format and its settings for reuse
- Folder automations that convert new files in a watched folder while Convertine is running
- Explorer menu: select files, right-click and choose **Convert with Convertine** (on Windows 11 it is under **Show more options**)
- Quick panel for converting files without opening the main window
- English and Turkish interface, light and dark theme
- Command-line tool: `cli/convertine.exe`
- Automatic release checks while the app is open. An installed copy built with update signing can verify and install new releases from **Settings** when the queue is idle and folder automations are paused. A portable copy links to the release page.

## Extra engines

Convertine downloads every missing engine by itself the first time it starts, installed and portable alike. They go into the current user's engine folder, so no administrator permission is needed. A bar at the top of the window shows the progress, and you can keep converting while it runs. If an engine cannot be downloaded (for example offline), the bar offers a retry and the next start tries again. Downloads are pinned to an exact version and verified with SHA-256 before installation. **Settings → Engines** lists each engine with its license. Silent setup can prepare the engines before the first start with `/S /ENGINES`.

| Engine | Used for | Download |
|---|---|---|
| FFmpeg | Video and audio | about 100 MB |
| PDFium | PDF and document pages to images, PDF text | about 4 MB |
| LibreOffice | Office documents (DOCX, PPTX, XLSX, ODT and others) | about 375 MB; the official MSI, unpacked for this user |
| Pandoc | Markdown, HTML, DOCX | about 45 MB |
| LibreDWG | Read DWG files for PDF/DXF export | about 13 MB |
| HEIC decoder | Read HEIC and HEIF photos | about 7 MB |

## Command line

```powershell
convertine convert photo.png --to webp --quality 85
convertine convert camera.CR2 --to tiff
convertine convert drawing.dwg --to pdf
convertine convert video.mkv --to mp4
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine batch photos --to jpeg --recursive --output converted
convertine engines list
```

Run `convertine --help` for every option. The full CLI reference is in [docs/TECHNICAL.md](docs/TECHNICAL.md).

## Build from source

Requirements: Rust (stable, MSVC), Visual Studio 2022 C++ Build Tools, Windows SDK, CMake, x64 Python 3.13 with pip, Node.js with npm, and cargo-tauri 2.13 or newer. The packaging inspection also uses a 7-Zip-compatible CLI.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libjxl.ps1
cd ui
npm install
cd ..
powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1
powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1 -SkipBuild
```

The installer is written to `target/x86_64-pc-windows-msvc/release/bundle/nsis/` and the portable ZIP to `target/portable/`. Tests:

```powershell
cargo test --workspace
cd ui
npm test
```

Build details, verified limits and troubleshooting: [docs/TECHNICAL.md](docs/TECHNICAL.md).

### Signed updates

Generate and back up a key pair with `cargo tauri signer generate -w <path-outside-the-repository>`. Configure the GitHub Actions variable `CONVERTINE_UPDATER_PUBLIC_KEY` and secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Run **Windows release** on `main` to build a draft with the installer, its version-bound signature, `latest.json`, and the portable ZIP. Publishing the draft enables updates for installed copies that trust the same key. Users of v0.1.0 need to install the first signed release manually.

## License

Convertine is licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Third-party licenses are listed in [THIRD_PARTY.md](THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](DEPENDENCY_LICENSES.md) and `LICENSES/`. FFmpeg and Pandoc are GPL programs; Convertine never bundles them and only runs them as separate processes.
