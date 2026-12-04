# Changelog

## Unreleased

- Render DOCX, DOC, ODT, RTF, PPTX, XLSX, HTML, Markdown and TXT documents to PNG, JPEG or TIFF page folders: one verified image per page or slide, with page range and DPI options.
- Install every conversion engine automatically: the app downloads missing engines in the background on first start, with a progress bar and retry, and setup no longer asks about engines.
- LibreOffice is now a managed engine installed per user from the official MSI, so it no longer needs administrator permission.
- Fix LibreOffice conversions failing with "file not found" when the output folder path is long.

## 0.3.0

- Export frames from rotated videos and convert PNG/JPEG images with large metadata blocks.
- Convert JSON decimals to numerically equivalent TOML values and report when their written form changes. Read Windows-1254/1252 TXT files for PDF conversion.
- Preserve legacy GZIP filenames, handle compound archive extensions and omit empty skipped-entry notices.
- Keep previews and analysis responsive during conversions. Recover failed queue workers and clean up temporary files left by interrupted work.
- Improve watched-folder deduplication and locked-file retries.
- Coordinate updater and engine installation with active work and recover abandoned engine staging folders.
- Validate numeric media settings, accept common format aliases in preset filters and localize new status messages.

## 0.2.0

- DWG → PDF/DXF and DXF → PDF for 2D drawings.
- Camera RAW, HEIC/HEIF, flattened PSD, AVIF, BMP and TGA photo conversion.
- Missing Windows runtimes and conversion engines can be installed from setup.
- Automatic release checks and signed Windows in-app updates.

## 0.1.0 — local Windows preview

- Verified native image/JPEG XL/PDF conversion, bounded codec threads, EXIF orientation and metadata controls.
- Optional isolated FFmpeg/PDFium/LibreOffice/Pandoc adapters; pure Rust archives, data and PDF tools.
- Persistent SQLite jobs, profiles, folder rules, quick panel and classic Explorer menu.
- Review corrections: stream-loss notices, safe engine lookup, archive path/bomb guards, bounded probes, atomic publication, versioned output/hash records, retry/backoff and import confirmation.
- Distribution/stability work: current-user NSIS choices, portable ZIP, TR/EN UI, local capped JSON logs and private error-report ZIP, explicit release-page checking, persistent resource/output defaults and retention.
- Automated evidence and precise remaining verification limits: docs/PHASE4.md. This is an unsigned preview; Windows 11 modern Explorer menu, AVIF encoding, PDF OCR/compression, advanced media editing and automatic updates are unavailable.


### Pre-release review corrections

- Remap Rust/MSVC build paths and block publication on private-data hits in binaries, compressed packages or public source candidates.
- Recover invalid saved settings with an in-app notice; retain background conversion work after all windows close.
- Keep automation dedupe/output identities independent of pruned history and enforce hardware preference in core planning.
- Redact relative/bare filenames, compare update versions, aggregate completion notifications and localize Explorer labels.
- Preserve Explorer opt-out on silent reinstall; place installer choices after Welcome/License.
- Read package versions from project configuration, remove public phase/tool traces, align EN/TR guides and add exact MPL source availability.
