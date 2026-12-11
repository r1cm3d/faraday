# M8 — Data Completeness and Validation

| Field | Value |
|---|---|
| Status | In progress |
| Version | 2 |
| Target done | ~81% |
| Depends on | M2 |
| Blocks | M9 |
| Hardware | **Yes (catalogs)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Replace placeholder data with validated data. The catalogs' bit positions are unvalidated community guesses, DTCs decode without meaning, and four J1979 modes are missing.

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

- [x] DTC description catalog
- [x] Description lookup in CLI output

### J1979 modes

- [x] Mode 02 (freeze frame)
- [x] Mode 05 (O2 sensor monitoring)
- [x] Mode 06 (on-board monitoring test results)
- [x] Mode 08 (control operation)
- [x] Mode 09 CalID/CVN

## Exit criteria

- [x] Every catalog feature round-trips (validated by M2 property tests; bit positions still need hardware confirmation)
- [x] `read-dtc` output carries real descriptions
- [x] All advertised J1979 modes return correct values against the emulator
- [ ] Hardware-validated bit positions for every catalogued block (M8 HIL)
- [ ] Per-module validation records committed

## Not in scope

- Release packaging (M9)

## Evidence log

> **Validation tracking:** on-vehicle validation status is maintained in
> [`../../hardware/HARDWARE_VALIDATION_LOG.md`](../../hardware/HARDWARE_VALIDATION_LOG.md)
> (the HIL memory file). Update it first, then mirror the outcome here.


| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `54be58d4426d` | DTC catalog: `protocol/dtc_catalog.rs` holds ~200 SAE J2012 descriptions across P/C/B/U; `Dtc::from_bytes` resolves catalog descriptions with a generic fallback; `read-dtc` integration test asserts "P0300 - Random/Multiple Cylinder Misfire Detected" end to end. |
| 2026-12-10 | `54be58d4426d` | J1979 modes: Mode 02 freeze frame (per-PID, strict 0x42 echo validation), Mode 05 O2 sensor (sensor 1-8, voltage + trim), Mode 06 monitoring test results (per-MID TID/unit/value/min-max, 0xFFFF = not reported), Mode 08 control operation (TID echo; core-only by design, no CLI, since it actuates hardware), Mode 09 CalID (16-byte ASCII records) and CVN (4-byte hex). Emulator answers every new service; 11 core tests, 5 emulator tests, 4 CLI integration tests (`freeze-frame`, `obd-monitoring`, `cal-info`, DTC descriptions). |
| 2026-12-10 | `54be58d4426d` | Remaining M8 scope is the hardware-validated catalog work: capture real dumps per module, confirm bit positions/checksums, and commit per-module validation records (date, VIN, firmware, source). |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | Software scope complete: DTC description catalog with CLI lookup, J1979 modes 02/05/06/08 and Mode 09 CalID/CVN. Catalog validation remains (hardware). |
