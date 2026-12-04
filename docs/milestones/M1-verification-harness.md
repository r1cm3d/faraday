# M1 — Verification Harness

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~39% |
| Depends on | — |
| Blocks | M2, M3, M6 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make it possible to prove behavior without a vehicle, including writes. Today the emulator only answers single-frame read requests, so write, restore, and profile paths have no automated coverage at all.

## Scope

### Emulator

- [ ] Reassemble ISO-TP multi-frame requests (FF + CF) before dispatching to the ECU
- [ ] Implement UDS `0x27` seed/key: request seed, verify key, track unlocked state per session
- [ ] Implement UDS `0x2E` writes with in-memory block state
- [ ] Track diagnostic session state (`0x10`) and reject services not allowed in that session
- [ ] Fault injection: timeout, negative response, `0x78` pending, BUS ERROR
- [ ] Configurable VIN, RPM, voltage, and scenario file

### Tests

- [ ] Integration harness that spawns the emulator PTY and drives the real CLI binary
- [ ] Cover every top-level command: `vin`, `read-dtc`, `clear-dtc`, `live`, `read-did`, `session`, `asbuilt dump`, `asbuilt show`, `asbuilt write`, `asbuilt restore`, `profile validate`, `profile apply`
- [ ] Assert that a write changes emulated state and that a restore reverts it
- [ ] Assert that injected faults surface as errors, not silent success
- [ ] Commit real bus traces under `tests/fixtures/`

### CI

- [ ] Workflow running `cargo fmt --check`, `cargo clippy --all-features --all-targets -- -D warnings`, `cargo test --all-features`, `cargo doc --no-deps`
- [ ] CI green from a clean checkout

## Exit criteria

- [ ] `asbuilt write` and `asbuilt restore` succeed against the emulator and change emulated state
- [ ] A fault-injection test proves the CLI reports a timeout instead of succeeding
- [ ] Every top-level CLI command has at least one integration test
- [ ] CI passes on a clean checkout

## Not in scope

- Multi-bit encoding (M2)
- ISO-TP flow control (M3)
- Real seed/key algorithm (M4)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
