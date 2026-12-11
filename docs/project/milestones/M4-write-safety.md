# M4 — Write Safety and Security Access

| Field | Value |
|---|---|
| Status | In progress |
| Version | 2 |
| Target done | ~65% |
| Depends on | M1, M2, M3 |
| Blocks | M5, M9 |
| Hardware | **Required (HIL)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make configuration writes defensible. This is the release gate for any write feature: the seed/key algorithm is currently an XOR placeholder and the safety preconditions are documented but not enforced.

## Scope

### Security access

- [ ] Capture a real seed/key exchange (record VIN, module, level, seed, key)
- [ ] Implement the actual algorithm and replace the XOR placeholder
- [ ] Known-answer test from the captured pair
- [ ] Validate access level, key length, and session behavior on hardware

### Preconditions

- [x] KOEO detection
- [x] Battery voltage ≥ 12.4 V check
- [x] No active communication DTCs
- [x] Refuse writes when a precondition fails, with an actionable message

### Write path

- [x] Dry-run by default, or require explicit `--commit` (match SPEC)
- [x] Full-module snapshot before a write, not just the affected block
- [x] Read-back verification after every `0x2E`
- [x] Automatic rollback on read-back mismatch
- [x] Rate limiting and BUS ERROR backoff

### Restore

- [x] Whitelist snapshot DIDs against the catalog
- [x] Validate block length and module/DID consistency
- [x] Fix `module_from_can_id` mapping to match `Module`

### Tests

- [x] Emulator tests: success, refusal, timeout, rollback
- [x] HIL test plan documented
- [ ] HIL: successful write followed by identical read-back
- [ ] HIL: induced mismatch triggers rollback and leaves the block unchanged

## Exit criteria

- [ ] HIL: write succeeds and reads back identical
- [ ] HIL: induced mismatch rolls back cleanly
- [x] Low-voltage, wrong-session, and unknown-DID attempts are refused with clear errors
- [x] Snapshot contains every block in the target module
- [x] Emulator covers success, refusal, timeout, and rollback

## Not in scope

- Real seed/key capture and validation (requires hardware; tracked here until M8 data work)
- Catalog data (M8)

## Evidence log

> **Validation tracking:** on-vehicle validation status is maintained in
> [`../../hardware/HARDWARE_VALIDATION_LOG.md`](../../hardware/HARDWARE_VALIDATION_LOG.md)
> (the HIL memory file). Update it first, then mirror the outcome here.


| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `d2afcf728b2f` | `CommandExecutor::check_write_preconditions` reads engine RPM and control-module voltage from the PCM via J1979 and stored DTCs from the target module; engine >100 rpm, voltage < 12.4 V, or any U-code DTC produces `Error::PreconditionsNotMet` with per-check reasons; unreadable readings fail closed. Unit tests cover the pass/fail matrix. |
| 2026-12-10 | `d2afcf728b2f` | `write_asbuilt_block` now reads the block first (skipping the write when identical), writes, reads back, and on mismatch writes the original bytes and verifies the rollback; `Error::WriteVerificationFailed` reports both the mismatch and the rollback outcome. `read_asbuilt_block` retries adapter bus errors 3 times with exponential backoff (new `Error::BusError` variant mapped from STN `BUS ERROR`/`CAN ERROR`/`FB ERROR`). Writes are rate-limited to ≥ 250 ms apart. |
| 2026-12-10 | `d2afcf728b2f` | CLI: `asbuilt write`, `asbuilt restore`, and `profile apply` are dry-run by default and require `--commit`; `--commit` runs preconditions, saves a full-module snapshot (every catalogued block), and confirms before writing. Restore validates every block against the catalog (DID whitelist, `expected_len`, module consistency) before any vehicle traffic, with preconditions run once per module; `module_from_can_id` now matches `Module` (ABS 7E2, RCM 7E3, PSCM 7E4, PAM 733, DSM 727, HVAC 703). |
| 2026-12-10 | `d2afcf728b2f` | Emulator: `--engine-off` (RPM 0 for KOEO), repeatable `--stored-dtc CODE` (mode 03 returns encoded codes), and `--mangle-write-readback` (corrupts the first read-back after a write once) enable refusal and rollback testing without hardware. Seven new CLI integration tests: dry-run default, engine-running refusal, low-voltage refusal, communication-DTC refusal, end-to-end rollback, restore DID whitelist, restore length check. |
| 2026-12-10 | `d2afcf728b2f` | HIL test plan documented in `../../hardware/HARDWARE_VALIDATION.md` §4.6 (rows H1–H10 mapped to exit criteria); refusal smoke tests in §4.7. Workspace: 184 tests passing, `clippy -D warnings`, `fmt`, `doc` clean. Remaining for M4 Done: seed/key capture, H1/H2 hardware execution. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Software scope complete: preconditions, verified writes with rollback, dry-run default + `--commit`, full-module snapshots, restore whitelist, emulator fault knobs, HIL test plan. HIL execution and seed/key capture remain. |
