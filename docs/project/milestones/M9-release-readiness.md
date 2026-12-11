# M9 — Release Readiness

| Field | Value |
|---|---|
| Status | In progress |
| Version | 2 |
| Target done | ≥90% |
| Depends on | M1–M8 |
| Blocks | — |
| Hardware | **Required (HIL)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make the honest claim shippable. This is a proof milestone: re-score the project with evidence and eliminate doc drift.

## Scope

### Documentation

- [x] Reconcile README with the shipped CLI
- [x] Reconcile `../../SPEC.md` phase claims
- [x] Reconcile `../../reference/AsBuilt.md`
- [x] Reconcile `../../reference/DIDs.md`
- [x] Update `docs/GAP_ANALYSIS.md` and remove resolved items

### Packaging

- [x] Release artifacts for the CLI and emulator
- [x] Versioning and changelog
- [x] Clean-machine install test
- [x] Security and safety notes for write operations

### Validation

- [ ] HIL regression checklist executed end to end
- [x] Final score review in `../PROGRESS.md`
- [x] Publish 1.0 criteria and residual-risk list

## Exit criteria

- [x] No documented command or flag is missing
- [ ] Full HIL regression passes on the target vehicle
- [x] Release artifact installs and runs on a clean machine
- [ ] `../PROGRESS.md` shows ≥90% done with evidence for every write-path claim

## Not in scope

- New features discovered during validation; they become new milestones

## Evidence log

> **Validation tracking:** on-vehicle validation status is maintained in
> [`../../hardware/HARDWARE_VALIDATION_LOG.md`](../../hardware/HARDWARE_VALIDATION_LOG.md)
> (the HIL memory file). Update it first, then mirror the outcome here.


| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | (this commit) | Doc reconciliation sweep: README status table, phases, and governance links refreshed; `../../SPEC.md` phase claims updated (Phases 1/2/5 marked Complete, mode lists and adapter model current); `../../reference/HS-CAN.md`, `../../reference/MS-CAN.md`, `../../reference/UDS.md`, and `../../hardware/Adapters.md` command examples rewritten for the real CLI (removed `--bus`, `test-bus`, `test-adapter`, `ping`, `scan-modules`, `wake-modules`, `security-status`, `check-preconditions`, `audit-log`, `write-did`, `--secure`, `--duration`, `--status-mask`, `--detailed`, `--manual-switching`, `--adapter bluetooth`); `../../reference/AsBuilt.md`/`../../reference/DIDs.md` reconciled in M5; `GAP_ANALYSIS.md` rewritten to contain only open gaps with resolved items moved to milestone evidence logs. |
| 2026-12-10 | (this commit) | Packaging: `../../../CHANGELOG.md` (Keep a Changelog, per-milestone entries); `Makefile` with namespaced targets (`build/release`, `release/verify`, `lint`, `doc`, `emu`); `scripts/install-verify.sh` builds release artifacts in an isolated target dir and runs both binaries — the check found and fixed a missing `--version` on `faraday-emu`. |
| 2026-12-10 | (this commit) | Safety notes: `../../../SECURITY.md` documents the eight defense layers of the write path, known limits (placeholder seed/key, community catalog data), and reporting guidance. `../RELEASE_CRITERIA.md` publishes the 1.0 exit criteria (software criteria met; hardware criteria 5–9 open) and the residual-risk register (R1–R7). |
| 2026-12-10 | `f679f2c`+ | Doc audit and reorganization: removed four superseded documents (PHASE_6_MILESTONE planning artifact, MANUAL_VALIDATION QA script superseded by CI, unvalidated ford_fusion research dump, GAP_ANALYSIS folded into RELEASE_CRITERIA + the HIL log); replaced CLAUDE.md's stale 139-line phase section (claimed unshipped M4/M5 work) with pointers; reorganized docs into reference/, hardware/, and project/ with all 120 links rewritten and verified; slimmed HARDWARE_VALIDATION.md to setup/rehearsal/troubleshooting (~150 lines, was ~740) with runbook steps consolidated in HARDWARE_VALIDATION_LOG.md; merged DeviceDetection.md into the guide and deleted it. |
| 2026-12-10 | (this commit) | Final score review: `../PROGRESS.md` re-scored to 90% built / 74% done with the doc sweep credited (docs 95/70, tests 90/75). The ≥90%-done 1.0 gate remains blocked by the hardware criteria (seed/key, HIL H1–H10, catalog validation). Workspace 247 tests; `clippy -D warnings`, `fmt`, `doc` clean. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Software scope complete: doc reconciliation, changelog, Makefile + install verification, SECURITY.md, 1.0 criteria + residual risks. HIL regression execution remains. |
