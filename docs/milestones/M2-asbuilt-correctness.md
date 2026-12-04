# M2 — As-Built Correctness

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~47% |
| Depends on | M1 |
| Blocks | M4, M5, M8 |
| Hardware | Not required |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Stop silently writing wrong values. The encoder currently uses `value & 1` and the decoder extracts a single bit, so every feature wider than one bit is corrupted.

## Scope

### Field model

- [ ] Add width, mask, and byte order to the feature model (extend `BitPosition` or add `FieldSpec`)
- [ ] Add width metadata to `AsBuiltBlock`
- [ ] Share one get/set implementation between encoder and decoder
- [ ] Remove the `value & 1` path and the single-bit extraction path
- [ ] Handle checksums where Ford blocks require them
- [ ] Catalog validation: reject overlapping fields, missing widths, and out-of-range defaults

### Tests

- [ ] Round-trip test for every catalog feature (encode → decode → compare)
- [ ] Property tests over widths 1–32 and arbitrary values
- [ ] Regression: `unlock_beeps = 2` round-trips as `2`
- [ ] Regression: `tpms_display_units = kpa` round-trips correctly
- [ ] Regression: `welcome_lighting = 3` decodes as `3`
- [ ] Emulator dump matches decoded values byte-for-byte

## Exit criteria

- [ ] No feature is representable without an explicit width
- [ ] Every catalog feature survives encode → decode → compare
- [ ] All three regressions above pass
- [ ] Catalog validation rejects malformed entries at load time

## Not in scope

- Catalog content for new modules (M8)
- Write preconditions (M4)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
