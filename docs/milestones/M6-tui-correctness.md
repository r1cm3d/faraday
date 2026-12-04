# M6 — TUI Correctness

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~73% |
| Depends on | M1, M3 |
| Blocks | M9 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make the TUI reflect reality. It currently never calls adapter `connect()`, polls only the active tab, and several advertised fields are never populated.

## Scope

### Connection and polling

- [ ] Call `executor.connect()` and initialize the bus before polling
- [ ] Background collection for all tabs with per-panel intervals
- [ ] Retry/backoff and `[N/A]` semantics
- [ ] Propagate panel errors instead of swallowing them

### Fields

- [ ] Transmission: line pressure and shift solenoids
- [ ] Body: lighting circuit health and HVAC blower
- [ ] ADAS: backup camera status and object detection confidence
- [ ] Infotainment: Bluetooth device count and software version
- [ ] Climate: blower speed
- [ ] Health: module voltage and software version
- [ ] Engine: request MAF (`0x10`) or remove the field

### Features

- [ ] `?` help overlay
- [ ] `e` JSONL export
- [ ] Analytics persistence to `~/.local/share/faraday/analytics.jsonl`
- [ ] Status-bar update rate and data-point count

### Tests

- [ ] Unit tests for decode/render logic
- [ ] Tab navigation tests
- [ ] Emulator-kill test: errors surface and the TUI does not panic
- [ ] Export output re-parses as valid JSONL

## Exit criteria

- [ ] TUI runs against the emulator with all tabs showing data or an explicit error
- [ ] No advertised field is permanently `--` without a documented reason
- [ ] Killing the emulator mid-session surfaces errors without a panic
- [ ] Export produces valid JSONL

## Not in scope

- New panels or visual redesign
- Adapter breadth (M7)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
