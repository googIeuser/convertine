# Distribution and pre-release verification

All changes remain uncommitted. Raw command output, local paths and screenshots are retained only under ignored `.deps/reports/` / `.deps/`; this document contains scrubbed summaries. No telemetry, upload or automatic update check is added.

## Review corrections

| Finding | Shared implementation and regression evidence |
|---|---|
| H1 Build paths | Release wrapper supplies Rust prefix maps and MSVC deterministic path maps to libjxl, bridge, libwebp and SQLite builds. Native cache identities include mapping flags. Release gate inspects public Git candidates, both EXEs, ZIP members and offline-extracted NSIS EXE/DLL/resources in UTF-8/UTF-16LE, case-insensitively. The old EXEs failed the gate. |
| H2 Saved preferences | Startup clamps machine-dependent values, recovers malformed JSON, drops an unusable temp folder, saves a private backup and shows an in-app notice. Save remains strict. Core tests and a seeded-private-DB GUI smoke cover recovery. |
| H3 Last-window close | Queued/running work and in-flight submissions retain the tray; tooltip shows counts/progress. A single bounded background monitor exits after drain when no other feature needs the process. Core decision tests plus a real three-job close/drain quick smoke. |
| M1 Retention | Dedupe has no job-history FK; legacy schema migrates without losing claims. Output identities survive pruning. Rule deletion expires its dedupe. Durable sequence prevents reusing historical job IDs. Tests prune/reopen/rescan claims, output identity and legacy FK migration. |
| M2 Public files | License generator removes local Cargo source annotations. Raw records moved out of the public tree; all generators now write ignored reports. Public-tree gate fails on personal builder paths, username/email/hostname. Required upstream legal notices remain intact. |
| M3 Hardware policy | Core media planning enforces hardware permission for profiles, automations and CLI. The applied process policy takes precedence over a different saved-settings snapshot; standalone callers read the saved policy. Regression tests include denial and the legitimate enabled control. |
| M4 MPL sources | Exact cssparser 0.37.0, dtoa-short 0.3.5 and option-ext 0.2.0 source archive/repository URLs and MPL availability added to THIRD_PARTY.md. |
| Report privacy | Structured sensitive fields plus absolute/relative/bare filenames are redacted; technical `codec / codec` and `MIT / Apache-2.0` strings remain. Tests include extensionless filenames. |
| Updates | Semver precedence comparison ignores build metadata; same/older releases display up-to-date. Only a newer release offers the existing correct GitHub repository link. |
| NSIS | Stored Explorer opt-out survives silent reinstall; registry reads clear errors. Adapted official Tauri template places hook pages after Welcome/License. The old package failed the real reinstall regression. |
| Explorer language | English/Turkish labels update with saved UI language; installer follows saved/installer language. Registry unit tests use the in-memory fake; explicit installer smoke checks real localized labels in its owned temporary installation. |
| Notifications | One aggregate notification per drained batch, using actual SQL counts. Five-job aggregation regression test. |
| Public text/version | Brand-only README titles, version-only sidebar, no phase labels or tool traces. Package/smoke versions read matching Cargo/Tauri configuration. EN/TR executable examples are parity-tested; installer-test HKCU warning is explicit in both guides. |

## Final verification results

Every final command below exited **0** on Windows 11 x64/MSVC. No commit, push or signing key was created. Exact raw outputs remain local-only under ignored `.deps/reports/phase4/current/`.

| Command / check | Seconds | Result |
|---|---:|---|
| `cargo fmt --all -- --check` | 0.473 | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | 6.908 | PASS |
| `cargo test --workspace -- --nocapture` | 104.103 | PASS |
| `npm.cmd install` | 1.399 | PASS |
| `npm.cmd run build` | 6.680 | PASS |
| `npx.cmd tsc --noEmit` | 3.362 | PASS |
| `npm.cmd test` | 1.641 | PASS |
| `npm.cmd run format:check` | 1.456 | PASS |
| `powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1 -DebugBuild -NoBundle -GuiSmoke` | 28.404 | PASS |
| `python -X utf8 scripts/gui_smoke.py` | 23.031 | PASS |
| `powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1 -DebugBuild -NoBundle` | 13.139 | PASS |
| `python -X utf8 scripts/quick_smoke.py` | 19.331 | PASS |
| `powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1` | 340.722 | PASS |
| `powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1 -SkipBuild` | 4.768 | PASS |
| `python -X utf8 scripts/release_gate.py --tree --artifacts` | 2.739 | PASS |
| `python -X utf8 scripts/test_release_tools.py` | 0.108 | PASS |
| `python -X utf8 scripts/distribution_smoke.py` | 12.045 | PASS |
| `python -X utf8 scripts/licenses.py` | 0.848 | PASS |
| `python -X utf8 scripts/check_native_flags.py` | 0.062 | PASS |
| `python -X utf8 scripts/perf_jxl.py --label phase4-final --sizes 12 48 --guard` | 99.969 | PASS |

- **153 Rust tests, 0 failures**; **13 Vitest tests**; **9 release-tool tests** passed. Four default external-engine tests print explicit skips because LibreOffice/Pandoc/PDFium are not left installed. The previous real TEMP-only engine matrix remains historical evidence; it was not relabeled as a fresh run here. FFmpeg is installed and its media tests ran.
- Full GUI smoke passed startup recovery/notice from a deliberately invalid private settings DB, image/JXL, audio, ordered PDF/merge, profile creation/use, watched output exactly once, theme, language and tray restoration.
- Normal-debug quick smoke passed single-instance forwarding and three real 12 MP JXL jobs: closing the final visible window retained the process/tray, every output reached verified done, then the process exited after drain. No release smoke hook is present.
- Real silent per-user install → release launch → language-change menu checks → uninstall passed. A separate Explorer opt-out install followed by silent reinstall without the opt-out flag preserved the saved disabled choice. Files, checked Convertine HKCU keys and startup value were removed. TEMP app data and portable extraction were deleted. Portable desktop/CLI share adjacent data; actual driver-free WebView2 argv stayed there.
- Release gate: **0 hits** in public Git candidates, both release EXEs, the ZIP (including nested members/names), and offline-extracted NSIS EXE/DLL/resources. It checks the builder's paths, account/email/hostname in UTF-8 and UTF-16LE case-insensitively, including non-ASCII case folding. Required upstream copyright/license identities are retained. Final build logs contain no ignored-pathmap D9007/D9024/D9027 warnings.
- NSIS page order was checked from the generated installer script: **Welcome → License → Explorer options → conditional Reinstall → Directory → Install files → Finish**. Interactive installer screenshots were not taken; this is generated-script evidence, not a claim of manually clicking those pages.
- Native Release optimization and the real JXL performance guard passed. Final release CLI `verify-jxl` returned `sha256_match: true` for both 12 MP and 48 MP JPEGs. The codec-performance run preceded the final runtime-permission-only change; native codec implementation/optimization was unchanged.

## Final artifacts

Paths are relative to the repository root. Both distributions include the CLI, EN/TR guides and full notices; managed engines and user data are excluded.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `target/release/convertine.exe` | 20161024 | `dc8120fa236ca4cdcac621d2dc65d48af8e9d89207f28babeceb726718c3714d` |
| `target/x86_64-pc-windows-msvc/release/convertine.exe` | 32174592 | `5e713b645bf951f91321c2ac524c0e25f82f80a6b86acef90f882a3219fcff5f` |
| `target/x86_64-pc-windows-msvc/release/bundle/nsis/Convertine_0.1.0_x64-setup.exe` | 14217708 | `3e9add7ff2454f170a37b3f3ef09713bd4f52eb324035a52ba61441784298794` |
| `target/portable/Convertine_0.1.0_windows-x64-portable.zip` | 19707034 | `7111f882514c3aea6361d1b448c2e69dfa12beb2011fadeaae641c361bd2319f` |

## Observed failures and fixes

The original binaries and targeted regressions failed before their fixes. Real old-package reinstall enabled an explicitly disabled Explorer menu; the final package preserves it. The first mapped native build failed with `C1090: PDB API call failed` in CMake's Debug compiler probe; selecting Release for that probe resolved it. MSVC `/pathmap` also requires `/experimental:deterministic`; `cc-rs` requires `CC_SHELL_ESCAPED_FLAGS=1` to parse quoted Windows flags. Those conditions were reproduced and regression-tested/configured rather than suppressing diagnostics. Final builds/gates pass with no ignored native mapping flags.

## Distribution boundaries

Native libjxl/libwebp and bundled SQLite, pure Rust conversion libraries and OFL Noto Sans ship with full notices. FFmpeg/FFprobe, PDFium, LibreOffice and Pandoc are external opt-in engines, not included in installer/portable. The 7-Zip-compatible NSIS inspection tool is developer-only and never shipped. See THIRD_PARTY.md and DEPENDENCY_LICENSES.md.

The packages are unsigned and require WebView2 and Microsoft Visual C++ v14 x64. No signing keys are generated. No clean Windows VM, physical tray mouse interaction, real sign-in/toast presentation or live GitHub release response is claimed. Technical engine/CLI messages can remain in their original language; application UI dictionaries have TR/EN translations. Known unavailable formats/features remain listed in the guides. Earlier Phase 4's real 5.258 GiB / 2,010-file stress run is historical evidence, not rerun or relabeled as a new pre-release measurement.
