# Faraday Implementation Gap Analysis

**Date:** 2026-12-04
**Scope:** README claims vs. current code in `crates/`
**Baseline verified:** `cargo test --all-features` passes 121 tests; `cargo clippy --all-features --all-targets -- -D warnings` is clean; read-only CLI paths work against `faraday-emu`.

## Short Version

The workspace is a solid, compiling MVP. The read-only diagnostics path works, the five-layer architecture exists, and the TUI can render. The phases are now marked as partial, but several safety-critical pieces are still missing or stubbed.

The biggest issues are:

1. The catalog's bit positions and any block checksums are unvalidated community guesses; the encoding machinery is correct since M2 but the data it applies is not hardware-confirmed.
2. The Ford seed-to-key algorithm is a placeholder and the write path has never been validated on hardware.
3. Write-safety preconditions, read-back verification, and full-module snapshots are not implemented.
4. The TUI never initializes the adapter, only polls the active tab, and several advertised fields are never populated.

Transport hardening (TX flow control, TesterPresent keepalive, `0x78` retry, per-command CAN-bus selection) was closed in M3 (`8c52120ea47f`).

---

## README Claim vs. Actual Implementation

| Phase / claim | Actual state |
|---|---|
| **Phase 1 - read-only OBD-II** | Basic `read-dtc`, `clear-dtc`, `live`, `vin` work with physical addressing and per-command bus selection (M3). Missing Mode 02/05/06/08, Mode 09 CalID/CVN, and DTC catalog descriptions. |
| **Phase 2 - UDS basics, full ISO-TP** | Implemented and emulator-tested (M3): sub-function echo validation, TesterPresent keepalive via `SessionManager`, `0x78` retry with bounded attempts and backoff, ISO-TP TX flow control (CTS/WAIT/overflow, BS/STmin), configurable padding, extended addressing, 1–4095-byte property tests, and CAN-bus selection on every UDS/J1979 command. |
| **Phase 3 - MS-CAN + as-built reads** | Only BCM, IPC, and PCM have tiny placeholder catalogs. No diff output, no raw/structured format choice. Most DIDs are unvalidated. Bus switching now happens on every command path (M3). |
| **Phase 4 - Security Access + write** | Write path exists; multi-bit encoding is correct since M2. Still unresolved: the seed-to-key algorithm is an unvalidated XOR placeholder; no voltage/KOEO/precondition checks; no write read-back; restore trusts snapshot DIDs. |
| **Phase 5 - YAML profiles** | `profile apply` exists, but reconnects the adapter for every feature, never checks the profile VIN against the vehicle, and has no rollback/atomicity. Multi-bit values now encode correctly. |
| **Phase 6 - comprehensive TUI** | 10 tabs render, but only the active tab is polled; adapter `connect()` is never called; many advertised fields are never written; export, help overlay, and analytics persistence are missing. |
| **`faraday-emu` exercises the complete stack** | True for reads, writes, sessions, security access, and fault injection. It reassembles multi-frame requests, implements `0x27`/`0x2E`, and backs 20 CLI integration tests. Since M3 it also performs the FC handshake in both directions and expires sessions after the S3 timeout; the lib target lets tests drive it in process. |

---

## Detailed Gaps

### 1. Safety-Critical Write Path

M4 software scope landed (`docs/milestones/M4-write-safety.md`); what remains needs hardware.

- **As-built encoding is fixed (M2, `0af3f251533e`).** `BitPosition` now carries an explicit `width` and `BitOrder`; `field::read_field`/`field::write_field` are shared by the encoder and decoder, `raw_value` is `u32`, and fields may cross byte boundaries. Every catalog feature round-trips, including the former failures (`unlock_beeps = 2`, `tpms_display_units = kpa`, `welcome_lighting = 3`). The remaining risk is that the catalog's bit positions and checksum algorithm are still community placeholders and need hardware validation (M8).
- **Seed-to-key is not real yet.** `crates/faraday-core/src/protocol/seed_key.rs` implements only `seed XOR 0xB3CA_4057`, with a test comment saying "replace with a pair validated against the real ECU." The spec itself marks this as requiring hardware validation. Until a real seed/key exchange is captured, Phase 4 cannot be trusted.
- **Closed in M4 (this milestone): preconditions are enforced.** `check_write_preconditions` reads engine RPM and control-module voltage from the PCM and stored DTCs from the target module; an engine running above 100 rpm, voltage below 12.4 V, or any U-code DTC refuses the write with an actionable message. Unreadable readings fail closed.
- **Closed in M4: the write path is verified.** `write_asbuilt_block` reads the block first, skips identical writes, verifies every `0x2E` by read-back, and rolls back to the original bytes (and verifies the rollback) on mismatch. Writes are rate-limited to ≥ 250 ms apart; DID reads retry adapter bus errors with exponential backoff (`Error::BusError`).
- **Closed in M4: dry-run is the default.** `asbuilt write`, `asbuilt restore`, and `profile apply` require an explicit `--commit`, matching SPEC.
- **Closed in M4: snapshots are full-module.** Every committed write captures all catalogued blocks of the target module, not just the affected block.
- **Closed in M4: restore is validated.** Snapshot blocks are whitelisted against the catalog, checked against `expected_len`, and the `module_from_can_id` mapping now matches `Module` (was mapping ABS to 760, RCM to 737, PSCM to 730, PAM to 736, DSM to 754).
- **Still open (hardware):** real seed/key validation, HIL rows H1/H2 in `docs/guides/HARDWARE_VALIDATION.md` §4.6 (successful write with identical read-back; induced mismatch with clean rollback).

### 2. Protocol and Transport

M3 (`8c52120ea47f`) closed most of this section. Remaining items are listed below it.

- **Closed in M3.** TX flow control (CTS/WAIT/overflow, BS/STmin), configurable padding, frame-length and extended-address validation, 1–4095-byte property tests, TesterPresent keepalive with `SessionManager`, `0x78` retry with bounded attempts and backoff, sub-function echo validation, session teardown, request length limits, bus selection on every UDS/J1979 command, J1979 physical addressing with multi-ECU frame filtering, and unknown-PID rejection. The emulator performs the FC handshake both ways and expires sessions after S3.
- **J1979 gaps remain:** no Modes 02/05/06/08, no Mode 09 CalID/CVN, and DTC descriptions are generic (`DTC P0300` has no meaning).
- **UDS gap remains:** no `0x19` ReadDTCInformation.
- **Keepalive is operation-driven, not a background task.** TesterPresent is sent by the session manager between operations (and after the S3 timeout re-enters the session), not by a free-running tokio task. Long single UDS operations that block longer than S3 internally are still covered by the `0x78` extended timeout, but a genuinely asynchronous keepalive task remains future work if a use case appears.

### 3. As-Built Catalog and Data

- Catalog covers only 3 modules and a handful of features: BCM 6 features, IPC 9, PCM 3. No APIM, HVAC, DSM, ABS, RCM, PAM, or PSCM configurations.
- Many DIDs and bit positions are explicitly placeholders or community guesses. There is no hardware-validation record in the repo.
- `AsBuiltBlock` now declares `expected_len`, and every `BitPosition` declares a mandatory width and bit order; the CLI validates the whole catalog at startup.
- Checksum support exists as a `Checksum::Sum8` hook applied after writes, but no built-in block enables it because the real Ford algorithm and placement are unverified.
- `asbuilt dump` outputs one YAML-ish format only; no raw hex or diff mode, contradicting the Phase 3 spec.
- `crates/faraday-asbuilt/src/lib.rs` documents the crate as data plus in-memory encoding only; it never talks to a vehicle.

### 4. CLI and Operations

- **Only `VLinkerFs` is supported.** No generic ELM327, no automatic adapter detection, no Bluetooth, no SocketCAN. The README's list of compatible adapters is not reflected in code.
- The vLinker STN command sequence (`ATZ`, `STI`, `STSLBRP`, `STFAP`, `STCP 24/25`, `STPX`, `STRX`) is untested against real hardware. There is no fallback or capability probing.
- `ModuleArg` is missing `Hvac` (`crates/faraday-cli/src/cli.rs:214-236`), so the CLI cannot target HVAC even though the TUI does. `Module::all()` also omits `Pscm` and `Dsm` (`crates/faraday-core/src/types.rs:172-184`).
- No `ecu-info` command despite `CommandExecutor::read_ecu_info`.
- No feature-list command, no output format selection, no diff command.
- `profile apply` opens a new adapter connection for every feature (`crates/faraday-cli/src/commands/profile.rs:107-115`), does not verify the profile VIN, and leaves the vehicle in a partially applied state if a later feature fails.
- `docs/AsBuilt.md` documents `--block`, `--byte`, `--bit`, `--commit`, and `write-did`, none of which exist in the CLI.

### 5. TUI

- **The adapter is never initialized.** `App::new` creates `VLinkerFs` but never calls `connect()` (`crates/faraday-tui/src/app.rs:153-156`). The CLI does; the TUI does not.
- **Only the active tab is polled.** `on_tick` updates `self.active_tab` only (`app.rs:178-193`). The SPEC's "background tokio tasks collect data for non-active tabs" is not implemented.
- **Advertised features not implemented:**
  - `e` export to JSONL: no key handler.
  - `?` help overlay: only a fixed help bar exists.
  - `~/.local/share/faraday/analytics.jsonl` persistence: no code.
  - Status-bar update rate and data-point count: absent.
- **Several panel fields are never populated:**
  - Transmission: `line_pressure`, `solenoids`.
  - Body: window motors, lighting, HVAC blower.
  - ADAS: backup camera, object detection confidence.
  - Infotainment: Bluetooth device count.
  - Climate: blower speed.
  - Health: module voltage and software version; it only does a heartbeat read.
- **Panel errors are often swallowed.** Most updates use `if let Ok(...)` and never set the panel `error` field, so failures look like missing data rather than errors.
- Engine panel reads `MAF` into the snapshot type but never requests PID `0x10`; it will always show `--`.
- No retry/backoff, no `[N/A]` handling beyond formatting, and no graceful-degradation tests.
- Zero TUI unit/integration tests.

### 6. Emulator and Tests

- **Emulator supports writes.** `SimulatedEcu` reassembles multi-frame requests, tracks diagnostic sessions and security access, handles `0x27`/`0x2E` with in-memory block state, and answers `0x22` from written state. `asbuilt write`/`restore` and `profile apply` now work end to end against it.
- Fault injection (`--fault none|timeout|negative|pending|bus-error`) and scenario configuration (`--scenario`, `--vin`, `--rpm`, `--voltage`) are implemented.
- Test coverage:
  - 46 `faraday-asbuilt` unit tests plus 7 catalog round-trip integration tests
  - 11 `faraday-core` tests
  - 37 `faraday-emu` tests
  - 20 emulator-driven CLI integration tests
  - 0 TUI tests
  - Deterministic protocol fixtures under `tests/fixtures/`, replayed by `replay_fixtures`
- CI workflow (`.github/workflows/ci.yml`) runs format check, clippy, tests, and docs.

### 7. Documentation and Dependencies

- README and SPEC mark incomplete phases as complete; `docs/AsBuilt.md` and `docs/DIDs.md` describe CLI syntax and features that do not exist.
- `bytes` is declared in `faraday-core` but unused; workspace entries for `nom` and `uuid` no longer back any crate dependency. `btleplug` and `socketcan` are documented as future layers but are not present.
- No release/packaging story beyond `make install`; `faraday-emu` is Unix-only (`nix` PTY).

---

## Recommended Implementation Order

### P0 - Correctness and Safety

1. **Validate the as-built catalog on hardware (M8).**
   - Confirm the DIDs, bit positions, widths, and checksum byte/algorithm for BCM, IPC, and PCM blocks against real dumps.
   - Enable `Checksum::Sum8` per block only once the placement is confirmed.
   - Add captured dumps to `tests/fixtures/` as HIL evidence.
2. **Replace the seed-to-key placeholder.**
   - Capture a real seed/key exchange on the target vehicle.
   - Validate access level, key length, and session behavior on real hardware.
   - Add a known-answer test from the captured pair.
3. **Implement real write safety.**
   - Preconditions: KOEO, battery voltage, no communication DTCs.
   - Dry-run by default or require explicit `--commit`.
   - Full-module snapshot before writes.
   - Read-back verification after every write.
   - Whitelist restore DIDs against the catalog.
   - Add rate limiting and BUS ERROR backoff.
4. ~~**Fix session management.**~~ Done in M3 (`8c52120ea47f`):
   - TesterPresent keepalive and S3 re-entry via `SessionManager` (operation-driven).
   - `0x78` response-pending handling with bounded retries and backoff.
   - Correct CAN bus selected in every UDS/J1979 command path.

### P1 - Testability

5. ~~**Extend `faraday-emu` in lockstep with transport hardening.**~~ Done in M3 (`8c52120ea47f`):
   - Flow-control handling and block size in both directions.
   - TesterPresent keepalive and S3 session timeout, driven by PTY-loop ticks or synthetic `tick()`.
   - Lib+bin split so `tests/session_keepalive.rs` can drive the full stack in process.
6. **Keep the CLI integration suite current** as commands and transport behavior change (20 emulator-driven tests today, all passing against the hardened FC handshake).
7. ~~**Add the missing ISO-TP property tests** for payloads 1-4095 bytes and flow-control edge cases.~~ Done in M3 (`8c52120ea47f`): SF 1–7 bytes assert no FC, MF 8–4095 round-trip, plus CTS/WAIT/overflow, BS/STmin, and block-boundary FC tests.

### P2 - Data and Feature Completeness

8. Replace placeholder as-built catalogs with validated BCM/IPC/PCM data, then add APIM/HVAC/DSM/ABS/RCM/PAM.
9. Add DTC descriptions and missing J1979 modes.
10. Add CLI commands/options documented but missing: `ecu-info`, feature listing, diff, raw/JSON output.

### P3 - TUI

11. Call `executor.connect()` and initialize the bus before polling.
12. Add background collectors for all tabs, retry/backoff, and real error propagation.
13. Populate the missing fields or remove them from the UI/help text.
14. Implement `e` export, `?` help overlay, analytics JSONL persistence, and status-bar metrics.
15. Add TUI tests for decode/render logic and tab behavior.

### P4 - Polish

16. Add a generic ELM327 link and SocketCAN link.
17. Add release packaging; CI (`fmt`, `clippy`, test, doc build) already runs on `main`.
18. Keep README/SPEC/docs in sync with the actual CLI and mark phases as partial until validated.

---

## Bottom Line

The project has a good architecture and a working read-only diagnostics path, but the README's "all phases complete" status is optimistic. The main blockers are not cosmetic: the security-access algorithm is unverified, the catalog's bit positions are unvalidated guesses, and the write path lacks the safety checks the documentation promises. Multi-bit encoding is correct as of M2, so the next lever is the write-safety layer rather than the encoder.
