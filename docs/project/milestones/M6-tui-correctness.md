# M6 — TUI Correctness

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~73% |
| Depends on | M1, M3 |
| Blocks | M9 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make the TUI a trustworthy diagnostic surface: the adapter is never initialized, only the active tab is polled, a dozen advertised fields have no data source, and the features the help promises (export, persistence) do not exist.

## Scope

### Connection and polling

- [x] Call `executor.connect()` and initialize the bus before polling
- [x] Background collection for all tabs with per-panel intervals
- [x] Retry/backoff and `[N/A]` semantics
- [x] Propagate panel errors instead of swallowing them

### Fields

- [x] Transmission: line pressure and shift solenoids
- [x] Body: lighting circuit health and HVAC blower
- [x] ADAS: backup camera status and object detection confidence
- [x] Infotainment: Bluetooth device count and software version
- [x] Climate: blower speed
- [x] Health: module voltage and software version
- [x] Engine: request MAF (`0x10`) or remove the field

### Features

- [x] `?` help overlay
- [x] `e` JSONL export
- [x] Analytics persistence to `~/.local/share/faraday/analytics.jsonl`
- [x] Status-bar update rate and data-point count

### Tests

- [x] Unit tests for decode/render logic
- [x] Tab navigation tests
- [x] Emulator-kill test: errors surface and the TUI does not panic
- [x] Export output re-parses as valid JSONL

## Exit criteria

- [x] TUI runs against the emulator with all tabs showing data or an explicit error
- [x] No advertised field is permanently `--` without a documented reason
- [x] Killing the emulator mid-session surfaces errors without a panic
- [x] Export produces valid JSONL

## Not in scope

- Hardware validation of the new DIDs (M8)
- Render snapshot/golden tests

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `ffec3453f67d` | `App::new` connects the VLinker link (ATZ/STI/STSLBRP/STFAP) and selects HS-CAN before the first poll; `on_tick` polls every panel on its own interval (Engine 250 ms … Health 5 s) regardless of visibility, with per-panel consecutive-error tracking: after 3 failures the panel's interval doubles up to 8× and recovers on the next success; errors surface in the status bar and per-tab error state. `faraday-tui` is now lib+bin and `App` is generic over the transport so tests drive it. |
| 2026-12-10 | `ffec3453f67d` | Field gaps closed with new emulator DIDs: Engine MAF (PID 0x10), Transmission line pressure (TCM 0xDD04) and 6 shift solenoids (0xDD05), Body lighting circuit health (BCM 0x4003) and HVAC blower (0xB003), ADAS camera status (PAM 0xE002) and detection confidence (0xE003), Infotainment Bluetooth device count (APIM 0xA003), Health per-module supply voltage (0x4001) and software part number (0xF194). `--` now only means "not yet received this session"; every advertised field populates against the emulator (asserted by tests). |
| 2026-12-10 | `ffec3453f67d` | Features: `?` help overlay (key bindings + panel help); `e` JSONL export of every panel's state to `~/.local/share/faraday/exports/` with a status-bar toast; engine analytics persist to `~/.local/share/faraday/analytics.jsonl` (one line per 5 s, write failures logged not fatal); status bar shows update rate and total data points. |
| 2026-12-10 | `ffec3453f67d` | Tests: 12 TUI unit tests (all-tab polling, field population incl. MAF/solenoids/blower/BT count, backoff + recovery timing, export re-parsed as JSON, analytics persistence, tab navigation wrap, render smoke tests for all 10 panels and the help overlay via `TestBackend`) plus an integration test that spawns the real emulator PTY, collects data, kills the emulator, and asserts three consecutive error polls without a panic. Workspace 211 tests; `clippy -D warnings`, `fmt`, `doc` clean. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Complete: connect + bus init, all-tab background polling with backoff, all advertised fields sourced, help overlay, JSONL export, analytics persistence, status-bar metrics, unit + emulator-kill tests. |
