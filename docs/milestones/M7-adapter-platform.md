# M7 — Adapter and Platform Breadth

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~77% |
| Depends on | M3 |
| Blocks | M9 |
| Hardware | Partial |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Stop being single-adapter software. Only `VLinkerFs` is implemented; the README lists adapters and buses the code does not support.

## Scope

### Adapter support

- [ ] Capability probing for STN vs. ELM327 command sets
- [ ] Generic ELM327 link
- [ ] Graceful fallback when an STN command is unsupported
- [ ] Adapter auto-detection
- [ ] Actionable error for unsupported adapters

### Platforms

- [ ] SocketCAN link (Linux) with loopback integration test
- [ ] Bluetooth transport if it can be tested; otherwise document as unsupported
- [ ] Decide and document platform support (emulator is currently Unix-only)

### Docs

- [ ] `docs/Adapters.md` matches the implemented matrix

## Exit criteria

- [ ] The same command works over ELM327 and STN paths in tests
- [ ] SocketCAN loopback integration test passes
- [ ] Unsupported adapters fail with an actionable message, not a timeout
- [ ] Adapter docs match the code

## Not in scope

- Windows support
- Wireless pairing UX

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
