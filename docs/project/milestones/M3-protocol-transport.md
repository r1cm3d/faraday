# M3 — Protocol and Transport Hardening

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~55% |
| Depends on | M1 |
| Blocks | M4, M6, M7 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make UDS and ISO-TP correct enough to trust on a live bus. The current transmit path ignores ECU flow control, Tester Present is a no-op, and `0x78` is unhandled.

## Scope

### ISO-TP

- [x] Transmit waits for `FC.CTS` before sending consecutive frames
- [x] Honor block size (`BS`) and separation time (`STmin`)
- [x] Handle `FC.WAIT` and receiver overflow
- [x] Configurable padding; preserve `0x55` default for compatibility
- [x] Validate frame length and extended addressing
- [x] Property tests for payloads 1–4095 bytes
- [x] Flow-control tests for `CTS`, `WAIT`, and overflow

### UDS

- [x] Real Tester Present keepalive via a session manager
- [x] `0x78` response-pending retry with bounded attempts and backoff
- [x] Sub-function echo validation
- [x] Request length limits
- [x] Session teardown on exit

### Bus selection

- [x] Select the correct CAN bus in every UDS command path
- [x] Select the correct CAN bus in every J1979 command path
- [x] Test asserting bus selection per command

### J1979

- [x] Multi-ECU response handling
- [x] Safe rejection of unknown PID responses instead of 1-byte default parsing

## Exit criteria

- [x] An extended session survives a read longer than the session timeout against the emulator
- [x] Property tests pass for all payload sizes 1–4095
- [x] Flow-control tests cover `CTS`, `WAIT`, and overflow
- [x] A test asserts bus selection for every command that targets MS-CAN
- [x] Unknown PID responses are rejected, not misparsed

## Not in scope

- Missing J1979 modes and `0x19` (M8)
- Catalog data (M8)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `8c52120ea47f` | `IsoTp::send(request_id, response_id, data)` waits for `FC.CTS`, honours BS/STmin, retries `FC.WAIT` (bounded), errors on overflow; `receive()` re-issues FC at block boundaries and skips other ECUs' frames. Padding configurable (`0x55` default), extended addressing with TX/RX validation. `proptest` round-trips payloads 8–4095 and asserts single frames 1–7 send no FC. |
| 2026-12-10 | `8c52120ea47f` | `Uds::request` retries `0x78` up to 10 times with 5 s extended timeout and linear backoff; sub-function echo checked on `0x10`/`0x27`/`0x3E`; request length limits enforced. `SessionManager` sends TesterPresent every 2 s, re-enters after S3, ends the session on teardown. |
| 2026-12-10 | `8c52120ea47f` | Every `CommandExecutor` UDS/J1979 path calls `set_can_bus(module.bus())` first; session reuse avoids duplicate `0x10`; module switches close the previous session. Tests assert bus calls for PCM (HS) vs BCM (MS), including DTC, VIN, and session commands. |
| 2026-12-10 | `8c52120ea47f` | J1979 requests now use physical addressing (module request ID) instead of `0x7DF`; PID length lookup is fallible and unknown/echo-mismatched PIDs are rejected; negative responses and DTC-count/VIN-length inconsistencies produce NRC errors. |
| 2026-12-10 | `8c52120ea47f` | Emulator sends `FC.CTS` for multi-frame requests and gates response CFs on the tester's FC (block size honoured); sessions expire after the 5 s S3 timeout via PTY-loop ticks; TesterPresent refreshes them. `faraday-emu` is lib+bin; `tests/session_keepalive.rs` drives `CommandExecutor`+ISO-TP against the in-process ECU for keepalive and expiry-recovery. |
| 2026-12-10 | `8c52120ea47f` | Workspace: 161 tests passing (was 121), `cargo clippy --all-features --all-targets -- -D warnings`, `cargo fmt`, and `cargo doc --no-deps` clean. All 20 CLI integration tests pass against the hardened stack, including multi-frame as-built writes through the new FC handshake. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Complete: ISO-TP flow control both directions, UDS session manager with keepalive and `0x78` retry, bus selection on every command path, J1979 hardening, emulator FC/S3 behaviour, lib+bin split |
