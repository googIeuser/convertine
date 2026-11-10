# Broad conversion support

Core/CLI/desktop share capability registration and real output verification for native images/JXL, FFmpeg media, PDF tools, archives, data and optional document engines. Unsupported or missing-engine routes are not advertised as available.

The Phase 2 checkpoint passed 67 Rust tests and six frontend tests. Real FFmpeg fixtures exercised remux/transcode, PCM equality, GIF/frames, progress and cancellation. Native tests exercised PDF page operations, safe archive repacking/extraction, structured-data conversions and Unicode text PDF. PDFium and LibreOffice/Pandoc also passed separate official TEMP-only engine runs; the tools were removed afterwards. Default tests print explicit conditional skips when those optional engines are absent.

Review corrections include absolute-only engine PATH discovery, complete stream-loss reporting, multi-member gzip, bounded archive expansion/PAX handling, correct text/CSV/UTF-16 detection, disabled remote Office updates, bounded media duration tolerance, safe process cwd/argv, and readable bounded stderr. Current feature limitations and exact external-engine license decisions are in README.md / README.tr.md and THIRD_PARTY.md.

Raw engine paths, fixture paths, measurements and command output are retained only in ignored `.deps/reports/`. See PHASE4.md for current scrubbed release verification.
