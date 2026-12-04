# M3 — Protocol and Transport Hardening

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~55% |
| Depends on | M1 |
| Blocks | M4, M6, M7 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make UDS and ISO-TP correct enough to trust on a live bus. The current transmit path ignores ECU flow control, Tester Present is a no-op, and `0x78` is unhandled.

## Scope

### ISO-TP

- [ ] Transmit waits for `FC.CTS` before sending consecutive frames
- [ ] Honor block size (`BS`) and separation time (`STmin`)
- [ ] Handle `FC.WAIT` and receiver overflow
- [ ] Configurable padding; preserve `0x55` default for compatibility
- [ ] Validate frame length and extended addressing
- [ ] Property tests for payloads 1–4095 bytes
- [ ] Flow-control tests for `CTS`, `WAIT`, and overflow

### UDS

- [ ] Real Tester Present keepalive via a session manager
- [ ] `0x78` response-pending retry with bounded attempts and backoff
- [ ] Sub-function echo validation
- [ ] Request length limits
- [ ] Session teardown on exit

### Bus selection

- [ ] Select the correct CAN bus in every UDS command path
- [ ] Select the correct CAN bus in every J1979 command path
- [ ] Test asserting bus selection per command

### J1979

- [ ] Multi-ECU response handling
- [ ] Safe rejection of unknown PID responses instead of 1-byte default parsing

## Exit criteria

- [ ] An extended session survives a read longer than the session timeout against the emulator
- [ ] Property tests pass for all payload sizes 1–4095
- [ ] Flow-control tests cover `CTS`, `WAIT`, and overflow
- [ ] A test asserts bus selection for every command that targets MS-CAN
- [ ] Unknown PID responses are rejected, not misparsed

## Not in scope

- Missing J1979 modes and `0x19` (M8)
- Catalog data (M8)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
