# M7 — Adapter and Platform Breadth

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~77% |
| Depends on | M3 |
| Blocks | M9 |
| Hardware | Partial |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Stop being single-adapter software. Only `VLinkerFs` is implemented; the README lists adapters and buses the code does not support.

## Scope

### Adapter support

- [x] Capability probing for STN vs. ELM327 command sets
- [x] Generic ELM327 link
- [x] Graceful fallback when an STN command is unsupported
- [x] Adapter auto-detection
- [x] Actionable error for unsupported adapters

### Platforms

- [x] SocketCAN link (Linux) with loopback integration test
- [x] Bluetooth transport if it can be tested; otherwise document as unsupported
- [x] Decide and document platform support (emulator is currently Unix-only)

### Docs

- [x] `../../hardware/Adapters.md` matches the implemented matrix

## Exit criteria

- [x] The same command works over ELM327 and STN paths in tests
- [x] SocketCAN loopback integration test passes
- [x] Unsupported adapters fail with an actionable message, not a timeout
- [x] Adapter docs match the code

## Not in scope

- Windows support
- Wireless pairing UX

## Evidence log

> **Validation tracking:** on-vehicle validation status is maintained in
> [`../../hardware/HARDWARE_VALIDATION_LOG.md`](../../hardware/HARDWARE_VALIDATION_LOG.md)
> (the HIL memory file). Update it first, then mirror the outcome here.


| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `59837bd4a6d3` | Detection: `classify_identity` classifies STI/ATI responses (STN/vLinker/OBDLink → STN; ELM327 → ELM327) and fails with an actionable "unrecognized adapter identity (STI: …, ATI: …); faraday supports STN-based adapters … and ELM327-compatible adapters" otherwise. Unit tests cover the classification matrix. |
| 2026-12-10 | `59837bd4a6d3` | `open_adapter` probes the port and returns the matching driver; the CLI `create_executor` uses it, so every command runs over either path. Integration test `vin_is_identical_over_stn_and_elm327_paths` asserts the same VIN over the STN emulator and the `--elm-only` emulator (which refuses every STN command, forcing the ELM327 fallback). |
| 2026-12-10 | `59837bd4a6d3` | Generic ELM327 link: original command set only (ATZ/ATE0/ATL0/ATS0/ATH1/ATSP6), frames via ATSH + payload hex, responses captured as ID+length+data lines. `set_can_bus(MsCan)` returns "MS-CAN switching requires an STN-based adapter…". Integration tests: HS-CAN DID read over ELM327 (`read-did --module pcm F190`) and the MS-CAN refusal for BCM reads. |
| 2026-12-10 | `59837bd4a6d3` | Emulator support: full ELM command set, bare hex payload lines (ATSH + frame), response frames returned inline as ID+length+data lines, `--elm-only` (STN commands answer `?`, identity presents as ELM327) and `--identity` (identification override for the unsupported-adapter test). |
| 2026-12-10 | `59837bd4a6d3` | SocketCAN: raw AF_CAN sockets via libc with no new runtime dependencies; missing interfaces fail with the exact `ip link add` remedy; loopback integration test creates `vcan0` when permitted (the CI workflow now does `sudo modprobe vcan && sudo ip link add dev vcan0 type vcan`) and skips otherwise. STN graceful fallback: optional STN init commands answering `?` are logged and skipped. |
| 2026-12-10 | `59837bd4a6d3` | Bluetooth documented as unsupported (cannot be validated without a Bluetooth adapter; btleplug transport deferred). Platform support recorded in `../../hardware/Adapters.md`: emulator is Unix-only (PTY), SocketCAN is Linux-only, serial links are cross-platform, Windows unsupported. Workspace 224 tests; `clippy -D warnings`, `fmt`, `doc` clean. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Complete: STN/ELM327 detection, generic ELM327 link, STN fallback tolerance, auto-detection wired into the CLI, SocketCAN link with loopback test, Bluetooth documented unsupported, Adapters.md matrix. |
