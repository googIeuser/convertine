# Validation

Current scrubbed results and review corrections are in [docs/PHASE4.md](docs/PHASE4.md). Historical feature checkpoints are summarized in [docs/PHASE2.md](docs/PHASE2.md) and [docs/PHASE3.md](docs/PHASE3.md).

Run `python -X utf8 scripts/validate_phase4.py rust ui gui quick bundle portable gate licenses` from the source root. The separate `distribution` group performs a real current-user install and HKCU changes, with private TEMP data and snapshot/restore safeguards; read the warnings in both READMEs first.

Raw execution records and screenshots are local-only under ignored `.deps/reports/` / `.deps/`, never part of the public repository or packages. Publishing requires the release path-remapping wrapper and a zero-hit release gate, not a direct unremapped Cargo build.
