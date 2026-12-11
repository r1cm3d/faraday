# Security and Safety Notes

This document describes faraday's write-safety design, its limits, and how to
report problems. Read it fully before using any write command on a vehicle.

## Scope of Risk

faraday writes **as-built configuration blocks** to vehicle ECUs over UDS
service `0x2E`. Incorrect configuration can disable safety features, strand a
vehicle, or brick a module. faraday never reflashes firmware (modes `34/36`
are out of scope), but configuration writes are still high-risk operations.

## Defense Layers

Every committed write (`--commit`) passes through the following gates, in
order. Each layer fails closed:

1. **Adapter validation.** The adapter must identify as STN (vLinker/OBDLink)
   or ELM327; unrecognized identities abort with the reported identity.
2. **Preconditions** (`commands/write_safety.rs`):
   - engine RPM ≤ ~100 (KOEO, engine off),
   - battery voltage ≥ 12.4 V,
   - no U-code communication DTCs in the target module.
   A reading that cannot be taken aborts the write — missing data never
   counts as "safe".
3. **DID blocklist.** Programming/identification DIDs (`F0xx`, `F1xx`) are
   rejected before any bus traffic.
4. **Session and security access.** Extended diagnostic session plus the
   Ford seed→key exchange (⚠ the algorithm is a placeholder pending hardware
   validation — see Residual Risks).
5. **Full-module snapshot.** Every catalogued block of the target module is
   read and persisted to `~/.local/share/faraday/snapshots/` *before* the
   write, so the entire module — not just the edited block — is recoverable.
6. **Rate limiting.** Writes are spaced ≥ 250 ms apart.
7. **Read-back verification.** After `0x2E` the block is read back and
   compared; on mismatch the original bytes are written back and verified.
8. **Restore validation.** `asbuilt restore` whitelists every snapshot DID
   against the catalog and checks block lengths before writing anything.

All write attempts (success, failure, rollback, dry-run) are appended to
`~/.local/share/faraday/audit.jsonl` with before/after hex.

## Known Limits

- **The seed→key algorithm is a placeholder** and has never been validated
  against a real ECU. Until a real pair is captured (see
  `docs/hardware/HARDWARE_VALIDATION.md` §4.3), real writes must be considered
  experimental regardless of the safety gates.
- **Catalog data is community-derived.** Bit positions may be wrong even
  though the encoder is correct; a "correct" write of wrong data is still a
  wrong configuration.
- **Dry-run is the default**, but `--commit --yes` skips the interactive
  confirmation — use it only in scripts you control.
- **No write-path telemetry on the bus.** faraday cannot detect another tool
  writing concurrently.

## Reporting

Open a GitHub issue with the audit-log record (redact the VIN), the command
line, the emulator/adapter kind, and the observed behavior. Do not post
full snapshots containing vehicle-identifying data.

## Operational Checklist (abbreviated)

- Engine off, ignition KOEO
- Battery ≥ 12.4 V
- No active communication DTCs
- Snapshot taken (automatic on `--commit`)
- Know the rollback command before you write:
  `faraday asbuilt restore <snapshot> --commit`
