# Material 3 implementation and verification

This document was recovered after an unexpected power loss: the former file
contained only NUL bytes. The preserved damaged file and integrity inventory are
under ignored `.deps/reports/review-fixes/`. This replacement describes the
current source and distinguishes fresh verification from earlier evidence.
No commit, push, branch, release executable or installer is created in this pass.
Tests use isolated data directories. The GUI harness refuses to start when an
installed Convertine process is already running; it never terminates that process.
Earlier distribution/release evidence is historical: see PHASE4.md and PHASE3.md.

## Design and preserved owner changes

Material roles are generated from the saved accent with
`@material/material-color-utilities` for light and dark. The app bundles Google
Sans Flex, including Latin and Latin Extended; no CDN is used. Tonal surfaces,
rounded cards/dialogs, pill navigation/buttons, visible focus and reduced-motion
handling are shared by main and Quick windows. English is the fresh-profile
language; Turkish remains selectable and persisted immediately.

The logo deliberately uses the owner's fixed slate palette: `#2F3A40`,
`#9FB4BE`, `#F4F7F8`, `#5F737D`. Its overlapping circle/rounded-square mark
is independent of the accent and light/dark theme. The SVG/PNG sources,
BrandMark component and regenerated Tauri icons are preserved. Owner changes to
recommendation spacing, installer icon-cache refresh and README copy are retained.

Native caption dark/light mode is applied before revealing each window. On
Windows 11, validated Material surface/on-surface/outline colours are applied to
DWM caption/text/border attributes; Windows 10 falls back to window theme.
High-contrast mode resets all three custom colours to DWMWA_COLOR_DEFAULT.
A contrast toggle during the session is picked up on the next scheme apply.
Destroyed window labels are removed from the ready set. Appearance/preferences
and display roots are injected before WebView load; localStorage is a pre-paint
cache, with backend preferences authoritative after load. Immediate appearance,
concurrency and language writes use the narrow command and the same queued
preference session as reloads. Persisted rows remain accepted if non-fatal
Explorer/tray follow-ups fail.

Displayed paths use displayText/shortenPaths. Known roots, including long/8.3
variants where available, become environment placeholders; longest root wins,
case-insensitively, with Windows separator/boundary semantics. Functional paths
remain real. Missing roots fall back to unmasked text, never whole-message
ellipses. Display roots are injected before the first render. URL authorities
are not interpreted as drive paths. Logs/version information/engine locations
and automation paths use the shared display layer.

Runtime user paths are distinct from build-machine paths. Display shortening is
not binary redaction. Release builds require the existing path-map wrapper and
`scripts/release_gate.py --tree --artifacts`; no new release binary scan is
claimed here. Historical PHASE4 evidence does not certify this debug build as
free of compiled build paths. Raw local verification logs remain ignored.

## Layout audit

The shared page stack owns 24 px external spacing; nested grids own 16 px gaps.
This fixes the common zero-gap cause between the Convert option grid and
Compression analysis, and between Profiles cards and profile transfer.
Virtual rows measure their content instead of clipping job/status text to a
fixed height. The settings Save footer is in flow and hidden unless dirty,
saving or showing a saved result. Filename ellipses retain full tooltips.

Standard real-GUI checks after a smoke-enabled debug build:

```powershell
python -X utf8 scripts/gui_smoke.py
python -X utf8 scripts/bughunt_regressions.py
python -X utf8 scripts/gui_flow_audit.py
python -X utf8 scripts/layout_audit.py
```

The isolated tauri-driver audit covers 900/1200/1600 px, light/dark, main and
Quick windows, fresh/successful/failed Home, image/PDF/media conversion states,
target menus, advanced options, real before/after comparison, measured analysis,
queue/history, profiles/import, automation/activity, expanded settings/engines,
version/log views and overlays. Optional engines are exercised only when found.
Each comparison submits that selection and waits for its own finished jobs;
old outputs are not attached to newly added files.

`scripts/layout_checks.js` reports selectors and rectangles for sibling card
intersections/gaps below 8 px, horizontal page/text overflow, clipped controls
and overlapping visible text ranges. Positive controls prove those checks fire.
Native/Radix overlays are distinct stacking contexts. Scroll-view clipping and
explicit tooltip-backed ellipsis are intentional, not blanket exclusions.
Screenshots and the authoritative `audit.json` are saved under
`.deps/reports/layout-audit/`; inspect contact sheets and full-size views too.
The heuristics supplement visual review rather than prove all visual behaviour.

## Home conversions

Eight supported choices replace the original three: PNG to JPG, JPG to PNG,
WebP to JPG, images to PDF, PDF to PNG, video to MP4, video/audio to MP3 and
DOCX to PDF. HEIC is omitted because decoding is unavailable. Optional routes
show their required engine and link directly to Settings / Engines when absent.
Tiles open a filtered picker or apply their target to a matching selection.

Successful published conversions record source/target count and last-use time
in SQLite. Frequent conversions use deterministic recency-weighted ranking;
empty usage is hidden, Settings can clear it, and retention prunes it. Home
shows the latest finished job, including failure, with appropriate output,
folder and repeat actions. Repeat restores settings without automatically
running a job. Paths use the common display layer.
Relevant tests: `usage_is_persistent_deduplicated_clearable_and_retained`,
`only_successful_published_jobs_record_usage_and_latest_failure_keeps_retry_options`,
`home_native_choices_exist_and_serialized_archive_format_round_trips`,
`ui/src/lib/home.test.ts`, `ui/src/pages/Home.test.tsx`.

## Bug-fix log: G1-G5 and F1-F13

Each finding below was confirmed by a failing regression before its correction.
An existing long-path protection is separately recorded as a non-reproduction.

| ID | Cause and fix | Regression test name / evidence |
|---|---|---|
| G1 | Old page-tree references imported unselected pages. Copy only selected pages' reachable graph, remap selected page references, omit old catalog/tree, widget/form ancestry and document structure; remove explicit destinations to omitted pages. Select/split/ranged merge/rotate share this copier. Document-level outlines, forms and named destinations are not preserved. | `selected_pdf_cannot_reach_unselected_page_tree`; original linked-PDF repro scans raw bytes and every decoded stream |
| G2 | The first 64 KiB decided encoding and replacement decoding concealed later corruption. Validate the entire input, choose legacy encoding from the start, and parse/verify through a strict streaming decoder without replacement or BOM override. Explicit malformed UTF-8/UTF-16 BOM inputs fail without publication. | `late_legacy_csv_never_publishes_replacement_characters`; `explicit_utf8_bom_with_malformed_tail_fails_without_publication`; original late Windows-1254 fixture |
| G3 | Commas within TSV cells won the delimiter heuristic. Explicit TSV always uses tab; CSV candidates require consistent record widths and stable precedence rather than most columns. Ambiguous unmarked encoding/delimiters remain heuristic and are reported. | `explicit_tsv_keeps_commas_in_cells`; `csv_sniffing_does_not_reward_commas_inside_tabular_cells` |
| G4 | Remount emptied local page text while retained pages were submitted. Workspace owns raw/validated text; file-set changes reset it and non-PDF submissions discard hidden pages. | `shows persisted/profile/repeat pages after a remount`; `resets page selection with a changed file set`; `scripts/bughunt_regressions.py` |
| G5 | Audio extraction was compared against container duration. Use the selected audio stream duration/Matroska DURATION tag, retaining counted fallback when unknown. | `extracts_shorter_audio_stream_from_video`; original 4-second video/1-second audio MKV |
| F1 | Invalid PDF text poisoned hidden options and disabled unrelated inputs. Invalid drafts never become sentinel page zero; only visible PDF options gate submission, with a visible range reason. | `does not send invalid hidden PDF pages and skips unsupported rows`; mounted/remount UI regression |
| F2 | Unsupported rows participated in target intersection and aborted batch. Use supported rows, show skipped count, omit hidden/system/shell metadata. CLI skips unsupported entries with count and exit 0 when remaining work succeeds; genuine conversion errors retain exit 5. | `unsupported inspection rows do not block valid batch targets`; `scan_excludes_generated_outputs_and_shell_metadata_at_every_depth`; `batch_skips_unsupported_files_with_a_count`; real UI regression |
| F3 | Lossy CSV reads and reused decoding made damaged text look verified. Whole-file validation plus strict actual/verification readers prevent replacement characters. | `late_legacy_csv_never_publishes_replacement_characters`; malformed-BOM regression |
| F4 | Read adapters/JSON verification wrapped cancellation as I/O/input errors. Map cancellation at conversion and queue Err boundaries and in copy/verification; CLI maps cancellation to 7. Successful publication wins late cancellation. | `tar_cancellation_during_copy_is_not_io_error`; `json_verification_cancellation_is_not_input_error`; `cancellation_from_read_adapter_has_cancelled_exit_code`; `cancelled_archive_read_has_cancelled_error` |
| F5 | Overwrite jobs shared a destination within one batch. Reject the entire conflicting enqueue atomically and ask for rename. | `batch_overwrite_rejects_duplicate_destinations` |
| F6 | Scan ignored only one exact output folder. Skip every directory named DEFAULT_OUTPUT_DIR, case-insensitively, at every depth. | `scan_excludes_generated_outputs_and_shell_metadata_at_every_depth` |
| F7 | Automatic output began at the first file parent, then appended the batch-relative path again. Base it on batchRoot; infer dropped-folder root; clear it with the selection. | `dragged folders use the batch root as automatic output base`; `keeps nested folders without escaping the output` |
| F8 | Rule editing lacked Cancel and profile creation silently replaced names. Cancel resets rule draft; explicit create rejects case-insensitive collisions atomically; editing is explicit. | `automation edit can be cancelled before creating another rule`; `explicit_profile_create_is_case_insensitively_non_destructive`; profile UI collision regression |
| F9 | Reload shared-root status stayed paused/retrying/limited and rewrote unchanged rows. Recompute per-rule status/recovery and UPSERT only on changes. | `shared_root_reenabled_rule_recovers_watching_state`; `unchanged_status_does_not_write_sqlite`; `offline_root_is_rearmed_and_logs_use_real_rule` |
| F10 | Split reparsed the entire PDF per page. Load inputs once, copy selected reachable graph for each output and report per-page progress. | `split_reports_each_page_and_honors_profile_stem`; 500 blank-page fixture benchmark described below |
| F11 | Cover art counted as dropped programme video and the UI discarded lossless guarantees on target changes. Distinguish attached pictures; copy artwork for FLAC/ALAC/MP3 and preserve the profile guarantee. Dropping ancillary cover art elsewhere does not invalidate PCM equality. | `lossless_audio_accepts_attached_cover_art`; `keeps lossless guarantees on media targets`; real ALAC-with-artwork conversion |
| F12 | Advisory stamp/item failures aborted before durable terminal state. Commit terminal job first, make stamp/item updates best-effort; rejected final transaction attempts separate failed state and releases the token. | `output_stamp_failure_cannot_strand_running_job`; `item_update_failure_cannot_rollback_terminal_job`; `terminal_transaction_failure_records_failure_instead_of_running` |
| F13 | Six busy-file retries permanently exhausted a watched file. Keep retrying readiness with capped backoff, retaining transient metadata failures. | `locked_file_is_retried_after_six_readiness_failures`: file held open for 15 seconds, then released without another event |

## Lower-priority fixes and UI polish

The labels below identify each item from the owner's LOW list for this report.

| ID / item | Cause and fix | Regression test name / evidence |
|---|---|---|
| L01 Analysis race | Shared operation id and stale completion updated another file. Unique operation id plus active request identity; ignore obsolete cancellation/errors. | `obsolete analysis cancellation and completion never affect the new path` |
| L02 Old job status | Input path alone attached historical results to a new selection. Associate current submitted job ids and target only. | `ignores old jobs when a file is newly selected`; layout comparisons now run fresh jobs |
| L03 Concurrent add | One busy flag/latest id lost earlier inspections. Track every active inspection and cancel all; busy ends after the last. | `tracks all concurrent inspections until completion and cancels all` |
| L04 DPI | Empty numeric draft wrote zero into hidden options. Use existing NumberField commit/clamp behaviour. | `empty numeric draft cannot poison persisted conversion options` |
| L05 Profiles | Trailing commas sent empty filters; stale/failed requests cleared targets; Export reused import confirmation; deletion left rule references. Normalize tokens, guard requests after unmount, show failures, reset import state and block referenced profile deletion transactionally. | `normalizes trailing commas before profile save`; `an obsolete filter request cannot clear current profile targets`; `shows a filter request failure rather than silently emptying targets`; `export invalidates the prior import preview and confirmation`; `profile_used_by_rule_cannot_be_deleted` |
| L06 GZIP name | Extraction used data instead of the filename. Preserve safe FNAME, falling back to archive stem; creation writes FNAME. | `gzip_extraction_preserves_header_name_or_archive_stem` |
| L07 Office GZIP | ZIP-based office inputs were unpacked as repack sources. Treat DOCX/XLSX as one GZIP file, preserving actual archive repacks. | `zip_based_office_document_to_gzip_is_a_single_file` |
| L08 PDF naming | Native tools ignored output_stem. Apply the sanitized profile stem to files/split folders. | `split_reports_each_page_and_honors_profile_stem` |
| L09 JSON order | Sorted maps/sets reordered keys and columns. Enable preserve_order and retain first appearance for CSV headers. | `json_column_order_follows_the_source` |
| L10 XLSX dates | Date cells exported serial numbers. Emit ISO dates/date-times for typed styled date values. | `xlsx_dates_are_iso_values_not_serial_numbers` |
| L11 Verification scratch | Default .tmp names were invisible to owned-partial recovery. Data uses FileStage. Archive uses a typed locked sidecar and .convertine-XXXXXX.partial directory. Stale recovery requires the marker and age, preserves locks/recent/unowned directories and checks every descendant against known sources. | `verification_files_use_owned_partial_names`; `archive_verification_directories_use_owned_partial_names`; `stale_scratch_recovery_requires_ownership_and_respects_locks_and_sources` |
| L12 CLI defaults/profile | Default 2 workers exceeded one core; profile tuning was silently discarded. Clamp default to available cores and reject conflicting explicit tuning. | `batch_default_fits_available_cores` (one/two/sixteen cores); `profile_does_not_silently_discard_tuning`; physical single-core hardware not exercised |
| L13 Long paths | Suspected tempfile persist failure was already addressed: publication paths use extended-length Windows spellings. No additional implementation change was needed. | `conversion_supports_long_input_and_output_paths`; real 471-character GUI path conversion |
| L14 Sizes | Hard-coded Turkish locale and signed unit threshold. Use selected locale and absolute magnitude for KB/MB/GB. | `formats signed sizes with the selected UI locale and absolute magnitude` |
| UI01 Heading | Common-conversion heading was all caps. Use sentence case in English/Turkish. | `unknown source uses the input extension and common tiles have no icon-only row`; Home rendering tests |
| UI02 Last job | Unknown source showed Source and failures were long/raw. Use upper-case input extension and localized bounded error line. | `unknown source uses the input extension and common tiles have no icon-only row`; failed Home render test |
| UI03 Tiles | Standalone arrow row wasted tile height. Remove that row and keep compact source/target labels. | Home render regression and layout audit |

## Verification after power-loss recovery

Fresh verification completed after recovery. All commands below exited 0;
previous successful logs are not relabeled as current.
The post-power-loss first Rust attempt exposed corrupt MSVC PDB files; only the
affected convertine-core package outputs were cleaned. The whole target directory
and shared dependency/native caches were retained. No source file was zero-byte
or NUL-filled except this document, which has been reconstructed.

Actual command outputs/timing JSON will remain under `.deps/reports/review-fixes/`.
Repro inputs remain under `.deps/bughunt/`; the original linked-PDF generator is
unchanged, with a corrected inspector that does not assume the broken old link
still exists. G4 is exercised through `scripts/bughunt_regressions.py`.

Earlier additional measurements, not a new benchmark claim: a 500-page blank PDF
split produced 500 files in 5.35 seconds, exit 0; real ALAC with PNG artwork to
FLAC retained artwork and passed decoded PCM equality. Exact ignored evidence is
`review-fixes/pdf500/result.json` and `review-fixes/artwork/result.json`.

## Boundaries

PDF document-level outlines/signatures/forms/attachments are not preserved, as
already documented in README. Unknown unmarked legacy encoding is inherently
heuristic; malformed explicit BOM encoding fails. Complete database write loss
cannot persist a terminal state; separate fallback and next-start recovery cannot
make an unwritable database durable.

No new real PDFium/LibreOffice/Pandoc engine execution is claimed when absent.
No physical single-core machine, actual CLI Ctrl+C delivery, screen reader,
native-picker completion/output-folder chooser, physical tray/toast appearance,
clean VM, Windows 10, installer/release build or new release binary path scan is
covered by this verification. FFmpeg is detected and exercised when available.
Development-only jsdom supports mounted React regressions and is not imported
into the app. The ordered-JSON feature and dependency/license inventories/notices
are preserved; no font/logo dependency is added in this recovery.

## Final post-recovery results

| Command | Time | Actual result (exit 0) |
|---|---:|---|
| `cd ui; npx tsc --noEmit -p .` | 4.99 s | PASS |
| `cd ui; npx vitest run` | 5.90 s | 72 passed, 19 files |
| `cd ui; npx prettier --check src` | 2.45 s | PASS |
| `cd ui; npm run build` | 14.22 s | Normal production UI; smoke flag unset; non-fatal chunk-size warning |
| `cargo fmt --all -- --check` | 0.70 s | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | 1.73 s | PASS |
| `cargo test --workspace` | 102.32 s | 201 passed, 0 failed, 0 ignored; 43 groups |
| `cargo build -p convertine-cli` | 4.02 s | PASS |
| `$env:VITE_GUI_SMOKE='1'; cargo tauri build --target x86_64-pc-windows-msvc --debug --no-bundle` | 42.95 s | PASS |
| `python -X utf8 scripts/gui_smoke.py` | 26.21 s | PASS, including English default, immediate language and saved-settings checks |
| `python -X utf8 scripts/bughunt_regressions.py` | 4.60 s | PASS G4/F1/F2 through real UI/IPC |
| `python -X utf8 scripts/gui_flow_audit.py` | 116.31 s | PASS: 72 records, 38 conversions, 14 keyboard page/width checks |
| `python -X utf8 scripts/layout_audit.py` | 265.11 s | PASS: 509 screenshots, zero violations |

Original GPT repros via `.deps/bughunt/verify_fixed.py` passed G1/G2/G3/G5:
one selected PDF page, no unselected secret stream in raw/decoded objects,
exact late Windows-1254 row and TSV fields, and valid shorter-audio MP3 export.
G4 uses the permanent real-UI regression listed above. The additional malformed
UTF-8 BOM CLI case exits 4 with `Invalid text encoding` and publishes nothing
(`bom-cli/result.json`). Corrupt input is expected to return nonzero; this is a
passing rejection check, not a failed conversion claim.

All 32 regenerated contact sheets covering the 509 screenshots were visually
inspected. Full-size 900 px Home/Convert/analysis/profile-transfer and 1600 px
Convert/compact Quick views supplement the overview. No additional overlap,
clipping or contrast issue was found. Raw images and audit manifest remain in
`.deps/reports/layout-audit/`.

No listed bug is left deferred. The former LOW archive-verification directory
cleanup is now implemented, with both regressions failing first and passing
after the fix (`scratch-red.log`, `archive-scratch-red.log`, corresponding green
logs). A known matching name is insufficient for recursive cleanup: a typed
sidecar, exclusive lease, stale age and descendant source checks are required.
The CLI core-limit regression also failed with the original constant two-worker
rule and passed after clamping (`cli-single-core-red.log` / `-green.log`).
The LOW long-path suspicion remained a verified non-reproduction of code already
fixed earlier; it did not require another publication change.

The recovered document has one cause/fix/test entry for every G/F id, every LOW
item and all three UI polish items. Existing design/native-caption/path display
behaviour and the fixed slate logo are preserved. Additional files touched during
recovery: core staging/archive verification/stale-partial cleanup plus their
regressions, CLI default-concurrency helper/test, and this document. Earlier
G/F changes remain in core PDF/data/media/queue/watch/profile/scan code, desktop
preview/profile IPC, UI workspace/PDF/analysis/profile/automation/Home/format
code, regression scripts, lockfiles and legal inventories. No identity/credit,
branch or Git publication metadata is added.

Final integrity check: 280 public text files parsed without empty/NUL/corrupt
source findings; no owned .partial or stray .tmp/.swp/.bak remains in source
or isolated report directories. Seventeen app/logo PNG/ICO images verified.
The final source-only release gate passed 307 roots with zero hits. No whole
target wipe was needed. Installed-owner processes were never terminated.
