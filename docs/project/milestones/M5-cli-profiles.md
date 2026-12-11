# M5 — CLI Completeness and Profiles

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~69% |
| Depends on | M2, M4 |
| Blocks | M9 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Ship the interface the docs promise. Several documented commands and flags do not exist, and `profile apply` reconnects per feature with no VIN check or atomicity.

## Scope

### Commands

- [x] `ecu-info` (wraps the existing `read_ecu_info`)
- [x] Feature listing per module
- [x] Diff command for block or snapshot comparison
- [x] Output formats: text, JSON, raw hex

### Modules

- [x] Add HVAC to `ModuleArg`
- [x] Add PSCM and DSM to `Module::all()`

### Profiles

- [x] Single adapter connection for the whole profile
- [x] VIN guard: refuse when the profile VIN does not match the vehicle
- [x] Atomic apply: roll back already-applied features on failure
- [x] Per-feature result reporting
- [x] Batch writes with the same guarantees

### Operations

- [x] Audit log schema versioning

### Docs

- [x] Every command and flag in `../../reference/AsBuilt.md` and `../../reference/DIDs.md` exists, or the doc is corrected

## Exit criteria

- [x] No documented command or flag is missing
- [x] Profile apply is all-or-nothing under injected failure
- [x] Profile apply refuses a VIN mismatch
- [x] `--output json` and `--output raw` produce stable, tested formats

## Not in scope

- TUI (M6)
- Adapter breadth (M7)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `8c52120ea47f` | `Module::all()` includes `Pscm` and `Dsm` (landed early with M3 so `Module::from_request_id` covers every module); bus-selection tests exercise PSCM (HS-CAN) and DSM (MS-CAN) mappings. |
| 2026-12-10 | `522fd72d6534` | New commands: `ecu-info --module <m> [--output]` (wraps `read_ecu_info`), `asbuilt list --module <m> [--output]` (every catalogued feature with its current decoded value), `asbuilt diff --module <m> --snapshot <file> [--output]` (per-block hex comparison with per-feature value changes). `--output text\|json\|raw` added to `read-did`, `asbuilt dump/show/list/diff`, and `ecu-info`; formats are built by pure functions in `output.rs` with stability unit tests and integration tests parsing the JSON. |
| 2026-12-10 | `522fd72d6534` | `ModuleArg::Hvac` added (and `module_name` mapping); integration test reads HVAC DID `F101` through the new variant. |
| 2026-12-10 | `522fd72d6534` | `profile apply` rework: one adapter connection for the whole profile; VIN guard reads the vehicle VIN (J1979/UDS) and refuses a mismatch in dry-run and commit modes; preconditions once per affected module; full-module snapshots once per module before any write; features applied in order through the verified write path (read-back + rollback per block, rate limiting); on any failure every affected module is restored from its snapshot before the command exits; per-feature results reported. |
| 2026-12-10 | `522fd72d6534` | Audit entries now carry `schema: 2` (`AUDIT_SCHEMA_VERSION`); profile apply writes `Write` audit records per feature and the rollback path is available for `Restore` records. |
| 2026-12-10 | `522fd72d6534` | Docs corrected: `../../reference/AsBuilt.md` and `../../reference/DIDs.md` examples rewritten for real commands and flags (removed `--block/--byte/--bit` write syntax, `write-did`, `--info-dids`, comma-separated DIDs, `0x726-01` DID format); new commands documented in both and in the README. |
| 2026-12-10 | `522fd72d6534` | Emulator: `--fail-write-after N` refuses one write after N successes (transient conditionsNotCorrect) so atomic rollback stays exercisable. Integration tests: `ecu-info` (text+JSON), `read-did` JSON/raw incl. HVAC, dump JSON/raw, `asbuilt list`, `asbuilt diff` (text+JSON), VIN mismatch refusal, matching-VIN apply, and all-or-nothing apply under injected write failure (35 integration tests total, up from 27). Workspace 198 tests; `clippy -D warnings`, `fmt`, `doc` clean. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | PSCM/DSM `Module::all()` item ticked — completed early in M3. |
| 2026-12-10 | Complete: ecu-info, list, diff, output formats, HVAC module, single-connection atomic profile apply with VIN guard, audit schema versioning, docs alignment. |
