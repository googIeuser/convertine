<img src="assets/logo.svg" width="56" height="56" alt="Convertine">

# Convertine

**English** | [Türkçe](README.tr.md)

Convertine is a file converter for Windows 10 and 11. It converts images, PDFs, video, audio, archives, data files and documents, one file or a whole folder at a time.

![Convertine home screen](docs/images/home.png)

## Download

Get the installer or the portable ZIP from [Releases](https://github.com/googIeuser/convertine/releases).

- **Installer** (`Convertine_<version>_x64-setup.exe`): installs for the current user without administrator rights. During setup you can add Convertine to the Explorer right-click menu and create a desktop shortcut.
- **Portable** (`Convertine_<version>_windows-x64-portable.zip`): extract the whole ZIP into a writable folder and run `convertine.exe`. Settings and history are kept in the `data` folder next to it.

Both need [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) (already part of Windows 11) and the [Microsoft Visual C++ x64 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170).

The packages are not code-signed yet, so Windows SmartScreen may show a warning the first time you run them.

## What it converts

| Type | Formats |
|---|---|
| Images | PNG, JPEG, WebP, JPEG XL, TIFF; several images into one PDF |
| PDF | Merge, split, pick and reorder pages, rotate; pages to PNG, JPEG or TIFF and text extraction (needs PDFium) |
| Video | MP4, MOV, MKV, AVI, WebM, WMV, FLV, MPEG, TS, GIF; video frames as images (needs FFmpeg) |
| Audio | MP3, WAV, FLAC, AAC, M4A, ALAC, OGG, Opus, AIFF, WMA; audio from video (needs FFmpeg) |
| Archives | ZIP, 7Z, TAR, TAR.GZ, TAR.XZ, GZIP; pack a folder or extract an archive |
| Data | CSV, TSV, JSON, YAML, TOML, XLSX; XML to JSON |
| Documents | TXT to PDF built in; DOCX, ODT, RTF, PPTX, HTML and Markdown need LibreOffice or Pandoc |

Every output is opened and checked after conversion, and a file that fails the check is not saved. Source files are never modified. A lossless conversion can make a file larger; the real sizes before and after are shown.

Not supported: AVIF output, animated or HDR images, encrypted PDFs and archives, OCR.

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

## Extra engines

Some conversions use a separate program that is not included in Convertine. Convertine finds copies already installed on your computer. FFmpeg and PDFium can also be installed from **Settings → Engines** after you accept their license.

| Engine | Used for | How to get it |
|---|---|---|
| FFmpeg | Video and audio | Settings → Engines |
| PDFium | PDF pages to images, PDF text | Settings → Engines |
| LibreOffice | Office documents | [libreoffice.org](https://www.libreoffice.org/download/download-libreoffice/) |
| Pandoc | Markdown, HTML, DOCX | [pandoc.org](https://pandoc.org/installing.html) |

## Command line

```powershell
convertine convert photo.png --to webp --quality 85
convertine convert video.mkv --to mp4
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine batch photos --to jpeg --recursive --output converted
convertine engines list
```

Run `convertine --help` for every option. The full CLI reference is in [docs/TECHNICAL.md](docs/TECHNICAL.md).

## Build from source

Requirements: Rust (stable, MSVC), Visual Studio 2022 C++ Build Tools, Windows SDK, CMake, Node.js with npm, and cargo-tauri 2.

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

## License

Convertine is licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). Third-party licenses are listed in [THIRD_PARTY.md](THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](DEPENDENCY_LICENSES.md) and `LICENSES/`. FFmpeg and Pandoc are GPL programs; Convertine never bundles them and only runs them as separate processes.
