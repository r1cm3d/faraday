# Release Criteria and Residual Risk

This document defines what "1.0" means for faraday and lists the residual
risks shipped with the current state.

## 1.0 Exit Criteria

faraday 1.0 is a **read-first diagnostic tool with guarded configuration
writes** for the Ford Fusion 2017 SEL. Version 1.0 is published only when all
of the following hold:

### Software (already satisfied)

1. ✅ All documented commands and flags exist and are tested (M5, M7–M8; the
   CLI and docs are reconciled).
2. ✅ Protocol/transport layer is emulator-proven: ISO-TP flow control both
   directions, UDS session management, property tests for payloads 1–4095.
3. ✅ Write-safety machinery implemented and emulator-tested (M4).
4. ✅ Automated suite green: fmt, clippy `-D warnings`, 247+ tests, docs.

### Hardware (blocks 1.0 until executed)

5. ⬜ Real seed/key pair captured; the placeholder XOR algorithm replaced and
   proven with a known-answer test (M4 §4.3).
6. ⬜ HIL rows H1–H10 executed and recorded
   (`../hardware/HARDWARE_VALIDATION.md` §4.6) — successful write reads back
   identical; induced mismatch rolls back cleanly.
7. ⬜ Catalog bit positions validated against real per-module dumps, with a
   committed validation record per module (date, VIN, firmware, source) —
   at minimum BCM, IPC, and PCM for 1.0.
8. ⬜ Full HIL regression checklist executed end to end on the target vehicle.
9. ⬜ `PROGRESS.md` done score ≥ 90% with evidence for every write-path claim.

## Residual Risks at Current State (0.1.0)

| # | Risk | Severity | Mitigation |
|---|---|---|---|
| R1 | Seed/key algorithm is an unvalidated XOR placeholder | HIGH | Writes are experimental; every committed write is snapshotted, verified, and rolled back on mismatch |
| R2 | Catalog bit positions are community guesses | HIGH for writes, LOW for reads | Encoders round-trip, but data may be wrong; validation records required before trusting writes |
| R3 | Real-adapter timing unvalidated (STN switching, ELM327 FC behavior) | MEDIUM | Emulator covers protocol semantics; HIL rows cover timing |
| R4 | DTC catalog is a common-code subset, not full J2012-DA | LOW | Unknown codes keep a documented generic description |
| R5 | Bluetooth transports unsupported | LOW | Documented; USB/serial and SocketCAN are the supported paths |
| R6 | Emulator is Unix-only (PTY) | LOW | Documented platform matrix in `../hardware/Adapters.md`; Windows out of scope |
| R7 | Mode 08 (control operation) implemented in the core without CLI exposure | LOW | Deliberate: actuating vehicle hardware stays out of the CLI until a safe use case is validated |

## Validation Tracking

Every hardware criterion above maps to a runbook in
[`../hardware/HARDWARE_VALIDATION_LOG.md`](../hardware/HARDWARE_VALIDATION_LOG.md)
(the HIL memory file), which holds the live pass/fail status per validation.
Update the log during each garage session; this document is re-evaluated
against it before any release decision.

## Release Mechanics

- Version: `0.1.0` (workspace), bumped to `1.0.0` when criteria 5–9 pass.
- Artifacts: `cargo build --release --bins` produces `faraday` and
  `faraday-emu` in `target/release/`; the `make release` target wraps this.
- Changelog: `../../CHANGELOG.md` (Keep a Changelog format).
