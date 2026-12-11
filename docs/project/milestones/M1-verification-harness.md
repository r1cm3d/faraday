# M1 — Verification Harness

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~39% |
| Depends on | — |
| Blocks | M2, M3, M6 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make it possible to prove behavior without a vehicle, including writes. At the start of M1 the emulator answered only single-frame read requests, so write, restore, and profile paths had no automated coverage at all.

## Scope

### Emulator

- [x] Reassemble ISO-TP multi-frame requests (FF + CF) before dispatching to the ECU
- [x] Implement UDS `0x27` seed/key: request seed, verify key, track unlocked state per session
- [x] Implement UDS `0x2E` writes with in-memory block state
- [x] Track diagnostic session state (`0x10`) and reject services not allowed in that session
- [x] Fault injection: timeout, negative response, `0x78` pending, BUS ERROR
- [x] Configurable VIN, RPM, voltage, and scenario file

### Tests

- [x] Integration harness that spawns the emulator PTY and drives the real CLI binary
- [x] Cover every top-level command: `vin`, `read-dtc`, `clear-dtc`, `live`, `read-did`, `session`, `asbuilt dump`, `asbuilt show`, `asbuilt write`, `asbuilt restore`, `profile validate`, `profile apply`
- [x] Assert that a write changes emulated state and that a restore reverts it
- [x] Assert that injected faults surface as errors, not silent success
- [x] Commit protocol fixtures under `tests/fixtures/` (emulator transcripts, replayed by `replay_fixtures`; real-vehicle captures are tracked under the HIL milestones)

### CI

- [x] Workflow running `cargo fmt --check`, `cargo clippy --all-features --all-targets -- -D warnings`, `cargo test --all-features`, `cargo doc --no-deps`
- [x] CI green from a clean checkout

## Exit criteria

- [x] `asbuilt write` and `asbuilt restore` succeed against the emulator and change emulated state
- [x] A fault-injection test proves the CLI reports a timeout instead of succeeding
- [x] Every top-level CLI command has at least one integration test
- [x] CI passes on a clean checkout

## Not in scope

- Multi-bit encoding (M2)
- ISO-TP flow control (M3)
- Real seed/key algorithm (M4)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| 2026-12-09 | — | `reassembles_multiframe_obd_request` plus four edge-case tests (missing FF, short data, invalid length, sequence mismatch). 20/20 `faraday-emu` tests, 55/55 workspace tests, clippy clean. |
| 2026-12-09 | — | UDS `0x27`/`0x2E` and session state: six new tests covering unlock, wrong key, missing session, missing security, and session reset. Manual E2E against `faraday-emu`: `asbuilt write` and `asbuilt restore` both exit 0 and the dump reflects the change. 26/26 `faraday-emu` tests, 61/61 workspace tests, clippy clean. |
| 2026-12-09 | — | PTY fault injection (`--fault none\|timeout\|negative\|pending\|bus-error`) and `crates/faraday-cli/tests/emulator_integration.rs`: 15 end-to-end tests spawning the emulator and driving the real `faraday` binary across all 12 top-level commands, including a write→dump→restore round trip and four injected-fault error tests. 30/30 `faraday-emu` tests, 80/80 workspace tests, clippy clean. |
| 2026-12-09 | — | Scenario configuration: `SimConfig` plus `--scenario`, `--vin`, `--rpm`, `--voltage`; deterministic protocol fixtures under `tests/fixtures/` replayed by `replay_fixtures`; `.github/workflows/ci.yml` running fmt, clippy, tests, and docs. 37/37 `faraday-emu` tests, 89/89 workspace tests, clippy and docs clean. |
| 2026-12-09 | — | All CI steps reproduced from `cargo clean` on Linux: `cargo fmt --all -- --check`, `cargo clippy --all-features --all-targets -- -D warnings`, `cargo test --all-features` (89/89), `cargo doc --no-deps`. |
| 2026-12-10 | `4ff1a0a` | GitHub Actions run [48437991266](https://github.com/r1cm3d/faraday/actions/runs/48437991266) green on `main`: format, clippy, 89/89 tests, docs. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-09 | v2: added scenario configuration and protocol fixtures; reworded the fixtures item to reflect emulator transcripts with real-vehicle captures deferred to HIL milestones |
