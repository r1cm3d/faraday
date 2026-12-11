# Changelog

All notable changes to faraday are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project does not
yet publish a stable release, so entries are grouped under the milestone that
delivered them.

## [0.1.0] — Unreleased

### Added

#### Verification harness (M1)
- `faraday-emu`: PTY-based ELM327/STN emulator with multi-frame requests,
  `0x27`/`0x2E` writes, session/security state, fault injection
  (`--fault none|timeout|negative|pending|bus-error`), scenario files, and
  CLI detection knobs (`--elm-only`, `--identity`, `--engine-off`,
  `--stored-dtc`, `--mangle-write-readback`, `--fail-write-after`).
- CLI integration suite driving the real binary over the emulator PTY.
- GitHub Actions CI (fmt, clippy, tests, docs, SocketCAN loopback).

#### As-built correctness (M2)
- Width/order-aware bit-field model (`BitPosition` with `width` and
  `BitOrder::Lsb0/Msb0`) shared by the encoder and decoder.
- `u32` feature values, cross-byte fields, `expected_len` and `Checksum`
  declarations, catalog validation at startup, property tests over widths
  1–32, and catalog-wide round trips.

#### Protocol and transport hardening (M3)
- ISO-TP transmit flow control: waits for `FC.CTS`, honours BS/STmin, retries
  bounded `FC.WAIT`, fails on overflow; configurable padding (default `0x55`);
  extended addressing; 1–4095-byte property tests.
- UDS `SessionManager`: TesterPresent keepalive, S3-timeout re-entry,
  session teardown; `0x78` response-pending retry with bounded attempts;
  sub-function echo validation; request length limits.
- CAN-bus selection on every UDS and J1979 command path.
- J1979 hardening: physical addressing, fallible PID lengths, unknown-PID
  rejection, negative-response mapping.
- Emulator: FC handshake in both directions and S3 session expiry.

#### Write safety (M4)
- Enforced preconditions: KOEO (engine off), battery ≥ 12.4 V, no active
  communication DTCs; unreadable readings fail closed.
- Read-back verification after every `0x2E` with automatic rollback to the
  original bytes on mismatch.
- Dry-run by default; real writes require `--commit`.
- Full-module snapshots (every catalogued block) before committed writes.
- Restore DID whitelist, block-length checks, module/DID consistency.
- Write rate limiting and BUS ERROR backoff on reads.

#### CLI completeness and profiles (M5)
- New commands: `ecu-info`, `asbuilt list`, `asbuilt diff`.
- `--output text|json|raw` on all data commands with stable, tested formats.
- Profile apply: single adapter connection, VIN guard, atomic all-or-nothing
  apply with snapshot rollback, per-feature reporting.
- Versioned audit records (`schema: 2`).
- HVAC added to `ModuleArg`.

#### TUI correctness (M6)
- Adapter `connect()` and HS-CAN initialization before polling.
- Background polling of every tab on per-panel intervals with per-panel
  backoff and error propagation.
- All advertised fields populated (MAF, line pressure, shift solenoids,
  lighting circuits, HVAC blower, ADAS camera/confidence, Bluetooth device
  count, per-module voltage and software versions).
- `?` help overlay, `e` JSONL export, analytics persistence, status-bar
  update-rate and data-point metrics.
- Render smoke tests and an emulator-kill integration test.

#### Adapter and platform breadth (M7)
- STI/ATI adapter probing with automatic STN/ELM327 detection.
- Generic ELM327 link (HS-CAN; actionable MS-CAN refusal).
- Linux SocketCAN link (raw `AF_CAN`, loopback-tested against `vcan0`).
- STN optional-command fallback; actionable unsupported-adapter errors.

#### Data completeness (M8, software scope)
- SAE J2012 DTC description catalog (~200 codes) wired into `read-dtc`.
- J1979 modes 02 (freeze frame), 05 (O2 monitoring), 06 (monitoring test
  results), 08 (control operation, core-only), and Mode 09 CalID/CVN.
- New CLI commands: `freeze-frame`, `obd-monitoring`, `cal-info`.

### Changed
- Writes to vehicle modules are refused unless the adapter identifies as a
  supported kind; MS-CAN access requires an STN-based adapter.
- `asbuilt write`, `asbuilt restore`, and `profile apply` are dry-run by
  default and require `--commit`.

### Security
- Programming DIDs (`F0xx`/`F1xx`) are blocked from writing.
- All write operations append to `~/.local/share/faraday/audit.jsonl`.
- See `SECURITY.md` for the write-safety design and reporting guidance.

### Unresolved (requires vehicle hardware)
- Ford seed→key algorithm validation (current implementation is a placeholder).
- HIL regression rows H1–H10 (`docs/hardware/HARDWARE_VALIDATION.md` §4.6).
- As-built catalog bit positions and checksum validation against real dumps.
