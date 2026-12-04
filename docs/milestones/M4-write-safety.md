# M4 — Write Safety and Security Access

| Field | Value |
|---|---|
| Status | Not started |
| Version | 1 |
| Target done | ~65% |
| Depends on | M1, M2, M3 |
| Blocks | M5, M9 |
| Hardware | **Required (HIL)** |
| Tracking | [Milestones index](../MILESTONES.md) |

## Goal

Make configuration writes defensible. This is the release gate for any write feature: the seed/key algorithm is currently an XOR placeholder and the safety preconditions are documented but not enforced.

## Scope

### Security access

- [ ] Capture a real seed/key exchange (record VIN, module, level, seed, key)
- [ ] Implement the actual algorithm and replace the XOR placeholder
- [ ] Known-answer test from the captured pair
- [ ] Validate access level, key length, and session behavior on hardware

### Preconditions

- [ ] KOEO detection
- [ ] Battery voltage ≥ 12.4 V check
- [ ] No active communication DTCs
- [ ] Refuse writes when a precondition fails, with an actionable message

### Write path

- [ ] Dry-run by default, or require explicit `--commit` (match SPEC)
- [ ] Full-module snapshot before a write, not just the affected block
- [ ] Read-back verification after every `0x2E`
- [ ] Automatic rollback on read-back mismatch
- [ ] Rate limiting and BUS ERROR backoff

### Restore

- [ ] Whitelist snapshot DIDs against the catalog
- [ ] Validate block length and module/DID consistency
- [ ] Fix `module_from_can_id` mapping to match `Module`

### Tests

- [ ] Emulator tests: success, refusal, timeout, rollback
- [ ] HIL test plan documented
- [ ] HIL: successful write followed by identical read-back
- [ ] HIL: induced mismatch triggers rollback and leaves the block unchanged

## Exit criteria

- [ ] HIL: write succeeds and reads back identical
- [ ] HIL: induced mismatch rolls back cleanly
- [ ] Low-voltage, wrong-session, and unknown-DID attempts are refused with clear errors
- [ ] Snapshot contains every block in the target module
- [ ] Emulator covers success, refusal, timeout, and rollback

## Not in scope

- New modules or catalog entries (M8)
- Profile atomicity (M5)

## Evidence log

| Date | Commit | Evidence |
|---|---|---|
| | | |

## Changelog

| Date | Change |
|---|---|
| 2026-12-04 | Created |
