# Faraday Progress Tracker

This document defines how project completion is measured and records how the numbers change over time. The live summary table lives in [`../../README.md`](../../README.md#-project-status); the evidence behind each score lives in the milestone evidence logs ([`milestones/`](milestones/)); the plan to close the gaps lives in [`MILESTONES.md`](MILESTONES.md).

## Method

Completion is measured with **weighted, acceptance-based scoring**, not phase checkboxes or lines of code. A phase can be mostly written and still mostly unvalidated, so the project reports two numbers:

- **Built** — the feature exists in some form.
- **Done** — acceptance criteria are met and evidence exists (unit test, emulator run, integration test, or hardware validation).

```text
built = Σ (weight × implemented_score)
done  = Σ (weight × validated_score)
```

Weights are fixed and sum to 100%. They reflect risk and importance, not effort. Protocol correctness and write safety carry the most weight because mistakes there can damage a vehicle.

## Score rubric

| Score | Meaning |
|---:|---|
| 0% | Not started |
| 25% | Design or scaffold only |
| 50% | Partial implementation, happy path incomplete |
| 75% | Implemented and unit/emulator-tested |
| 100% | Acceptance criteria met; integration-tested; hardware-validated where required; documented |

### Status mapping

| Symbol | Range |
|---|---|
| ✅ Done | 90–100% validated |
| 🟡 Implemented | 60–89% built, partial validation |
| 🟠 Partial | 25–59% built |
| 🔴 Missing | 0–24% built |

## Workstreams and definitions of done

| Workstream | Weight | Done means |
|---|---:|---|
| J1979 / OBD-II | 12% | All advertised modes and PIDs return correct values; DTCs carry descriptions; multi-ECU responses handled; CAN bus initialized per command; emulator tests pass |
| UDS services | 12% | `0x10`/`0x19`/`0x22`/`0x27`/`0x2E`/`0x3E` implemented with keepalive, `0x78` retry, sub-function echo checks, and correct bus selection; validated on hardware |
| ISO-TP transport | 10% | TX honours flow control (BS/STmin, WAIT, overflow); extended addressing supported; 1–4095-byte property tests pass |
| Link / adapters / CAN switching | 8% | Adapter capabilities probed; generic ELM327 and SocketCAN paths work; STN sequence validated; bus selection automatic |
| As-built model and catalog | 12% | Multi-bit/byte fields encode and decode correctly; catalog validated per module; checksums handled; diff and raw output available |
| Write safety and security access | 15% | Real seed/key validated; KOEO/voltage/DTC preconditions enforced; full-module snapshot; read-back verification; atomic rollback; restore whitelist |
| CLI and profiles | 8% | All documented commands and options exist; profile apply is atomic and VIN-checked; output formats selectable |
| TUI diagnostics | 8% | Adapter initialized; all tabs polled; every advertised field populated; export/help/persistence implemented; errors surfaced; tests exist |
| Emulator | 5% | Multi-frame requests, `0x27`/`0x2E` writes, session and security state, fault injection, configurable scenarios |
| Tests / CI / hardware validation | 6% | CLI/TUI/integration suites; CI runs fmt, clippy, tests, docs; HIL validation recorded; fixtures committed |
| Docs and packaging | 4% | Docs match the shipped CLI; phase claims accurate; release and packaging path defined |

## Score history

| Date | Commit | Built | Done | Notes |
|---|---|---:|---:|---|
| 2026-12-04 | `5b52e5f` | 60% | 36% | Initial weighted baseline. Read paths work against `faraday-emu`; write path experimental. |
| 2026-12-09 | — | 65% | 41% | M1 complete: emulator multi-frame/write/session/security/fault/scenario support, 17 CLI integration tests, replayed fixtures, CI workflow. Emulator 100/100; tests/CI 75/60. |
| 2026-12-10 | `0af3f251533e` | 71% | 48% | M2 complete: width/order-aware field model shared by encoder and decoder, u32 values, cross-byte fields, catalog validation at startup, checksum hook, property tests over widths 1–32, catalog-wide round trips. As-built 85/70; CLI/profiles 80/60. 121 tests. |
| 2026-12-10 | `8c52120ea47f` | 78% | 59% | M3 complete: ISO-TP TX flow control (CTS/WAIT/overflow, BS/STmin), extended addressing, 1–4095 property tests; UDS SessionManager with TesterPresent keepalive, `0x78` retry, sub-function echo checks, teardown; bus selection on every command path; J1979 physical addressing, unknown-PID rejection, negative-response mapping; emulator FC handshake and S3 timeout, lib+bin split. ISO-TP 95/85; UDS 90/75; J1979 85/75; link 65/40; tests 80/65. 161 tests. |
| 2026-12-10 | `d2afcf728b2f` | 82% | 64% | M4 software scope: enforced preconditions (KOEO, ≥12.4 V, no communication DTCs) with fail-closed readings; write verification with automatic rollback; dry-run default + `--commit` on write/restore/profile apply; full-module snapshots; restore DID whitelist, length checks, and corrected module mapping; write rate limiting and BUS ERROR backoff; emulator `--engine-off`/`--stored-dtc`/`--mangle-write-readback` knobs; HIL test plan (H1–H10). Write safety 75/45; CLI 85/65; tests 85/70. 184 tests. HIL execution and seed/key capture remain. |
| 2026-12-10 | `522fd72d6534` | 83% | 66% | M5 complete: `ecu-info`, `asbuilt list`, `asbuilt diff`, stable `--output text/json/raw` formats on all data commands; HVAC in `ModuleArg`; profile apply rewritten with a single adapter connection, VIN guard, atomic all-or-nothing apply with snapshot rollback, and per-feature reporting; audit schema v2; AsBuilt/DIDs docs aligned with the real CLI. CLI 100/90. 198 tests. |
| 2026-12-10 | `ffec3453f67d` | 88% | 72% | M6 complete: TUI connects and initializes the adapter, polls all tabs on per-panel intervals with backoff and error propagation; every advertised field populated (new emulator DIDs: 0xDD04/0xDD05, 0x4003, 0xB003, 0xE002/0xE003, 0xA003, per-module 0x4001/0xF194); `?` help overlay, `e` JSONL export, analytics persistence, status-bar metrics. TUI 95/85. 211 tests. |
| 2026-12-10 | `59837bd4a6d3` | 88% | 73% | M7 complete: STI/ATI adapter probing with auto-detection in the CLI; generic ELM327 link validated against the emulator (same VIN over both paths); MS-CAN refusal on ELM327 with actionable error; STN optional-command fallback; SocketCAN link (raw libc) with vcan loopback test (CI creates vcan0); Bluetooth documented unsupported; Adapters.md matrix. Link 90/75; docs 80/50. 224 tests. |
| 2026-12-10 | `54be58d4426d` | 89% | 73% | M8 software scope: DTC description catalog (~200 SAE J2012 codes) with CLI lookup; J1979 modes 02/05/06/08 and Mode 09 CalID/CVN implemented and emulator-tested; new CLI commands freeze-frame, obd-monitoring, cal-info. J1979 92/80. 247 tests. Catalog validation remains (hardware). |
| 2026-12-10 | (this commit) | 90% | 74% | M9 software scope: doc reconciliation sweep across README/SPEC/AsBuilt/DIDs/GAP_ANALYSIS/HS-CAN/MS-CAN/UDS/Adapters (phantom commands removed); CHANGELOG.md; SECURITY.md (write-path defense layers); docs/RELEASE_CRITERIA.md (1.0 criteria + residual risks R1–R7); Makefile (namespaced release/lint/emu targets); scripts/install-verify.sh with clean-target build and run check. Docs 95/70; tests 90/75. 247 tests. HIL regression and the ≥90% done gate remain (hardware). |

## Rules for updating

1. Never mark a workstream complete from code presence alone.
2. Record the commit hash and date with every change.
3. Never move an item above 75% without an automated or emulator test.
4. Never move a write-path item to 100% without real-vehicle validation and rollback proof.
5. Cap partial implementations at 50% unless the happy path is complete and tested.
6. When a score changes, add a row to the history table and update the README summary.
7. Score evidence lives in the milestone evidence logs and `RELEASE_CRITERIA.md`; this document only tracks scores.
