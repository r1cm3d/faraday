# M8 — Data Completeness and Validation

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~81% |
| Depends on | M2 |
| Blocks | M9 |
| Hardware | **Required (HIL)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Replace placeholder data with validated Ford data. Only BCM, IPC, and PCM exist, with a handful of unverified DIDs and no validation record.

## Scope

### Catalogs

- [ ] Validate and expand BCM
- [ ] Validate and expand IPC
- [ ] Validate and expand PCM
- [ ] APIM catalog
- [ ] HVAC catalog
- [ ] DSM catalog
- [ ] ABS catalog
- [ ] RCM catalog
- [ ] PAM catalog
- [ ] PSCM catalog
- [ ] Per-module validation record: date, VIN, firmware, source

### DTCs

- [ ] DTC description catalog
- [ ] Description lookup in CLI output

### J1979 modes

- [ ] Mode 02 (freeze frame)
- [ ] Mode 05 (O2 sensor monitoring)
- [ ] Mode 06 (on-board monitoring test results)
- [ ] Mode 08 (control operation)
- [ ] Mode 09 CalID/CVN

## Exit criteria

- [ ] Every advertised module has at least one validated block and a recorded evidence trail
- [ ] DTCs render with descriptions
- [ ] New modes have emulator tests and HIL spot checks
- [ ] No catalog entry is marked validated without a record

## Not in scope

- Firmware flashing or calibration
- `0x19` ReadDTCInformation (track separately)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
