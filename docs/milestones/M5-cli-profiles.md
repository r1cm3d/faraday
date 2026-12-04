# M5 — CLI Completeness and Profiles

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~69% |
| Depends on | M2, M4 |
| Blocks | M9 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Ship the interface the docs promise. Several documented commands and flags do not exist, and `profile apply` reconnects per feature with no VIN check or atomicity.

## Scope

### Commands

- [ ] `ecu-info` (wraps the existing `read_ecu_info`)
- [ ] Feature listing per module
- [ ] Diff command for block or snapshot comparison
- [ ] Output formats: text, JSON, raw hex

### Modules

- [ ] Add HVAC to `ModuleArg`
- [ ] Add PSCM and DSM to `Module::all()`

### Profiles

- [ ] Single adapter connection for the whole profile
- [ ] VIN guard: refuse when the profile VIN does not match the vehicle
- [ ] Atomic apply: roll back already-applied features on failure
- [ ] Per-feature result reporting
- [ ] Batch writes with the same guarantees

### Operations

- [ ] Audit log schema versioning

### Docs

- [ ] Every command and flag in `docs/AsBuilt.md` and `docs/DIDs.md` exists, or the doc is corrected

## Exit criteria

- [ ] No documented command or flag is missing
- [ ] Profile apply is all-or-nothing under injected failure
- [ ] Profile apply refuses a VIN mismatch
- [ ] `--output json` and `--output raw` produce stable, tested formats

## Not in scope

- TUI (M6)
- Adapter breadth (M7)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
