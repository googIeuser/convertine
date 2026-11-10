# Profiles and desktop workflows

Implemented persistent built-in/user profiles with safe naming, category recommendations, explicitly enabled folder automations, a classic per-user Explorer menu, a single-instance always-on-top quick panel, and measured sample compression analysis. Windows 11's modern Explorer menu remains unavailable.

The Phase 3 checkpoint passed 101 Rust tests and eight frontend tests. Official Tauri WebDriver smoke exercised profile creation/use, watched output exactly once, quick conversion, ordered PDF/audio conversion and theme changes. Release JXL timing/byte-reconstruction checks passed at that checkpoint. The subsequent review corrected registry test hygiene, watcher readiness/filter/hash caching, offline-root retry, per-file lock backoff, versioned output identity, import preview/collision confirmation, history retention, SSIM alpha handling and initial window/tray behavior.

Pre-release corrections now also preserve automation dedupe across history retention, retain queued/running work when windows close, enforce hardware policy in core, recover saved settings and remove build-machine paths from distribution. See PHASE4.md for current results and the two READMEs for the user guide.

All raw logs, machine-local artifacts and screenshots are retained only under ignored `.deps/reports/` or `.deps/` smoke directories, outside the public source tree.
