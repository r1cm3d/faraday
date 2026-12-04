# M9 — Release Readiness

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ≥90% |
| Depends on | M1–M8 |
| Blocks | — |
| Hardware | **Required (HIL)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make the honest claim shippable. This is a proof milestone: re-score the project with evidence and eliminate doc drift.

## Scope

### Documentation

- [ ] Reconcile README with the shipped CLI
- [ ] Reconcile `docs/SPEC.md` phase claims
- [ ] Reconcile `docs/AsBuilt.md`
- [ ] Reconcile `docs/DIDs.md`
- [ ] Update `docs/GAP_ANALYSIS.md` and remove resolved items

### Packaging

- [ ] Release artifacts for the CLI and emulator
- [ ] Versioning and changelog
- [ ] Clean-machine install test
- [ ] Security and safety notes for write operations

### Validation

- [ ] HIL regression checklist executed end to end
- [ ] Final score review in `PROGRESS.md`
- [ ] Publish 1.0 criteria and residual-risk list

## Exit criteria

- [ ] No documented command or flag is missing
- [ ] Full HIL regression passes on the target vehicle
- [ ] Release artifact installs and runs on a clean machine
- [ ] `PROGRESS.md` shows ≥90% done with evidence for every write-path claim

## Not in scope

- New features discovered during validation; they become new milestones

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
