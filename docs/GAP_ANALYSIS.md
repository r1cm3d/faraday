# GAP_ANALYSIS — Current State

Tracks the honest distance between what faraday advertises and what the code
does. Everything resolved by M1–M8 has been removed from this file; the
history of what was closed and when lives in the milestone evidence logs
(`docs/milestones/`) and the score history in [`PROGRESS.md`](PROGRESS.md).

Updated: 2026-12-10 (after M8 software scope)

## Short Version

The remaining gaps are all **data and hardware validation**, not software
capability:

1. The as-built catalogs' bit positions and the block checksum algorithm are
   unvalidated community guesses; the encoding machinery is proven (M2), the
   data is not (M8 HIL).
2. The Ford seed-to-key algorithm is a placeholder (`seed XOR 0xB3CA_4057`)
   and the write path has never touched a real ECU (M4 HIL).
3. The adapter drivers (STN/ELM327/SocketCAN) are emulator- and
   loopback-tested only; real-adapter timing (STN bus switching, ELM327
   flow-control behavior) is unvalidated (M8/M9 HIL).
4. The DTC description catalog covers common codes; full J2012-DA coverage
   grows with use (M8 backlog).

## README Claim vs. Actual Implementation

| Phase / claim | Actual state |
|---|---|
| **Phase 1 - read-only OBD-II** | ✅ All read commands implemented with physical addressing, per-command bus selection, SAE J2012 DTC descriptions, and modes 02/05/06/08 + CalID/CVN. Emulator-tested; hardware-validated response data still pending. |
| **Phase 2 - UDS basics, full ISO-TP** | ✅ Implemented and emulator-tested (M3): sub-function echo validation, TesterPresent keepalive via `SessionManager`, `0x78` retry, ISO-TP TX flow control, extended addressing, 1–4095-byte property tests, CAN-bus selection on every command. |
| **Phase 3 - MS-CAN + as-built reads** | ✅ Reads with `--output text/json/raw`, `asbuilt list/diff`, `ecu-info` (M5). Catalog *data* still needs hardware validation (M8 HIL). |
| **Phase 4 - Security Access + write** | ✅ Safety machinery complete and emulator-tested (M4): preconditions, read-back verification with rollback, dry-run default, full-module snapshots, restore whitelist, rate limiting, BUS ERROR backoff. Seed/key algorithm remains an unvalidated XOR placeholder — **hardware capture required**. |
| **Phase 5 - YAML profiles** | ✅ Single adapter connection, VIN guard, atomic all-or-nothing apply with snapshot rollback, per-feature reporting (M5). |
| **Phase 6 - comprehensive TUI** | ✅ Connect + bus init, all-tab background polling with backoff, every advertised field populated, help overlay, JSONL export, analytics persistence, status metrics (M6). |
| **`faraday-emu` exercises the complete stack** | ✅ Reads, writes, sessions, security access, fault injection, FC handshake in both directions, S3 session timeout, adapter-detection modes (`--elm-only`, `--identity`), refusal/rollback knobs, in-process lib. |

## Detailed Gaps

### 1. Safety-Critical Write Path (hardware)

- **Seed-to-key is not real.** `crates/faraday-core/src/protocol/seed_key.rs`
  implements only `seed XOR 0xB3CA_4057`. A captured seed/key pair from the
  vehicle is required before any write can be trusted (M4 HIL, see
  `docs/guides/HARDWARE_VALIDATION.md` §4.3).
- **HIL rows H1/H2 open:** successful write reads back identical, and an
  induced mismatch rolls back cleanly, on the target vehicle.
- **Catalog bit positions and checksums** are community data; every catalog
  feature round-trips in software (M2) but the data needs a real dump (M8 HIL).

### 2. Protocol and Transport

- **J1979 gaps:** DTC descriptions cover common codes, not full J2012-DA.
- **UDS gap:** no `0x19` ReadDTCInformation.
- **Keepalive is operation-driven**, not a free-running background task
  (documented decision; revisit only if a use case appears).
- **Real-adapter timing validation** (STN bus-switch latency, ELM327 FC
  behavior, SocketCAN at bus speed) is HIL work.

### 3. As-Built Catalog and Data

- Catalogs exist for BCM, IPC, and PCM with placeholder community data.
- APIM, HVAC, DSM, ABS, RCM, PAM, and PSCM catalogs do not exist; the CLI and
  TUI reject or `N/A` them until hardware data lands (fail-closed by design).

## Recommended Implementation Order

### P0 - Hardware Validation (blocks 1.0)

1. Capture a real seed/key exchange (M4 §4.3) and implement the real
   algorithm with a known-answer test.
2. Execute HIL rows H1–H10 from `docs/guides/HARDWARE_VALIDATION.md` §4.6.
3. Capture per-module block dumps; validate bit positions and checksums;
   commit validation records (date, VIN, firmware, source).

### P1 - Remaining Software (optional before 1.0)

4. Grow the DTC catalog toward full J2012-DA coverage.
5. `0x19` ReadDTCInformation if needed for the vehicle's DTC history.
6. Release packaging polish (see `docs/RELEASE_CRITERIA.md`).

## Bottom Line

The software scope of M1–M8 is complete: 247 automated tests cover protocol,
transport, write safety, CLI, TUI, emulator, and adapter paths. What separates
the project from 1.0 is vehicle time: seed/key capture, HIL write validation,
and catalog validation — all documented, none executable without hardware.
