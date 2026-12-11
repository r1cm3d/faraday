# M2 — As-Built Correctness

| Field | Value |
|---|---|
| Status | Done |
| Version | 2 |
| Target done | ~47% |
| Depends on | M1 |
| Blocks | M4, M5, M8 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Stop silently writing wrong values. At the start of M2 the encoder used `value & 1` and the decoder extracted a single bit, so every feature wider than one bit was corrupted.

## Scope

### Field model

- [x] Add width, mask, and byte order to the feature model (extend `BitPosition` or add `FieldSpec`)
- [x] Add width metadata to `AsBuiltBlock`
- [x] Share one get/set implementation between encoder and decoder
- [x] Remove the `value & 1` path and the single-bit extraction path
- [x] Handle checksums where Ford blocks require them (mechanism: `Checksum::Sum8`, applied on write and validated; no built-in block enables it until the Ford algorithm is confirmed on hardware — tracked under M8)
- [x] Catalog validation: reject overlapping fields, missing widths, and out-of-range defaults

### Tests

- [x] Round-trip test for every catalog feature (encode → decode → compare)
- [x] Property tests over widths 1–32 and arbitrary values
- [x] Regression: `unlock_beeps = 2` round-trips as `2`
- [x] Regression: `tpms_display_units = kpa` round-trips correctly
- [x] Regression: `welcome_lighting = 3` decodes as `3`
- [x] Emulator dump matches decoded values byte-for-byte

## Exit criteria

- [x] No feature is representable without an explicit width
- [x] Every catalog feature survives encode → decode → compare
- [x] All three regressions above pass
- [x] Catalog validation rejects malformed entries at load time

## Not in scope

- Catalog content for new modules (M8)
- Write preconditions (M4)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| 2026-12-10 | `0af3f251533e` | `field.rs` property test `roundtrips_any_width_and_value` over widths 1–32, both bit orders, arbitrary values; unit tests for cross-byte and full-width fields. 46 `faraday-asbuilt` unit tests. |
| 2026-12-10 | `0af3f251533e` | `crates/faraday-asbuilt/tests/catalog_roundtrip.rs`: `every_catalog_feature_roundtrips` (encode → decode for all 18 catalog features), `unlock_beeps_two_roundtrips_as_two`, `tpms_display_units_kpa_roundtrips`, `welcome_lighting_three_decodes_as_three`, `catalog_rejects_zero_width`, `catalog_rejects_overlap`. 7 integration tests. |
| 2026-12-10 | `0af3f251533e` | `emulator_integration.rs`: `asbuilt_show_decodes_multibit_feature` (welcome_lighting = `3 seconds`, raw 3), `asbuilt_show_decodes_tpms_units` (`kpa`, raw 8), `write_multibit_feature_round_trips` (writes unlock_beeps=2, dump shows `0008020000020000`, show reads `Double Beep`, raw 2). |
| 2026-12-10 | `0af3f251533e` | CLI validates the full catalog before every command (`catalog::validate_all` in `main.rs`). Workspace: 121/121 tests, clippy clean, fmt clean. |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
| 2026-12-10 | v2: marked done; checksum support scoped to the mechanism (no built-in block enables it pending hardware validation) |
