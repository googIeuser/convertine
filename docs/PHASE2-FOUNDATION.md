# Engine foundation

The external-engine foundation resolves managed executables before absolute PATH entries, uses explicit argv without a shell, and runs tools in bounded Windows Job Objects with cancellation/timeouts/output limits. Version discovery is lazy. FFmpeg/PDFium installation requires an explicit action, license acceptance and pinned SHA-256 validation; neither is bundled.

The original foundation slice passed its 40-test checkpoint. Real official engine downloads, hash checks, extraction and temporary cleanup were exercised in later validation. See THIRD_PARTY.md for pinned source/license decisions, README.md for current behavior and PHASE4.md for the final release checks.

Raw execution records are local-only under ignored `.deps/reports/`. They are not committed or shipped.
