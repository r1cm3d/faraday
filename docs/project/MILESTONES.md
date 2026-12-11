# Faraday Milestones

This document is the index for the milestone plan. Each milestone has its own versioned checklist under `milestones/`, with scope, exit criteria, an evidence log, and a changelog. Progress is tracked in git and in [`PROGRESS.md`](PROGRESS.md), not in an external issue tracker.

Milestones are orthogonal to the historical Phase 1–6 numbering: they are defined by **exit criteria and evidence**, not by feature area.

## Status values

| Status | Meaning |
|---|---|
| Not started | No work merged |
| In progress | Some checklist items complete |
| Blocked | Waiting on a dependency or hardware access |
| Done | All exit criteria demonstrated and evidence logged |

## Overview

| ID | Milestone | Status | Size | Depends on | HIL | Target done |
|---|---|---|---:|---:|---:|---:|
| [M1](milestones/M1-verification-harness.md) | Verification harness | Done | L | — | No | ~39% |
| [M2](milestones/M2-asbuilt-correctness.md) | As-built correctness | Done | M | M1 | No | ~47% |
| [M3](milestones/M3-protocol-transport.md) | Protocol and transport hardening | Done | L | M1 | No | ~55% |
| [M4](milestones/M4-write-safety.md) | Write safety and security access | In progress | L | M1–M3 | **Yes** | ~65% |
| [M5](milestones/M5-cli-profiles.md) | CLI completeness and profiles | Done | M | M2, M4 | No | ~69% |
| [M6](milestones/M6-tui-correctness.md) | TUI correctness | Done | M | M1, M3 | No | ~73% |
| [M7](milestones/M7-adapter-platform.md) | Adapter and platform breadth | Done | M | M3 | Partial | ~77% |
| [M8](milestones/M8-data-completeness.md) | Data completeness and validation | In progress | L | M2 | **Yes** | ~81% |
| [M9](milestones/M9-release-readiness.md) | Release readiness | In progress | M | All | **Yes** | ≥90% |

Critical path: **M1 → M2 → M3 → M4**. Hardware access for M4 and M8 is the longest lead item and should be scheduled before M3 finishes.

## Hardware validation tracking

All on-vehicle validation work is tracked in
[`../hardware/HARDWARE_VALIDATION_LOG.md`](../hardware/HARDWARE_VALIDATION_LOG.md) —
the HIL memory file. It contains the per-milestone runbooks (steps, commands,
expected results) and the status board that must be updated after every garage
session before any milestone evidence is touched.

## Status detail

Checklist-based progress per milestone (ticked scope + exit-criteria items over the total in each milestone file, see each file's checklist for the item-level state). Updated at every milestone exit.

| ID | Milestone | Done so far | Remaining | % done |
|---|---|---|---|---:|
| [M1](milestones/M1-verification-harness.md) | Verification harness | Emulator with multi-frame/`0x27`/`0x2E`/sessions/faults/scenarios, fixture replay, 27 CLI integration tests, CI workflow | Nothing — complete | **100%** (Done) |
| [M2](milestones/M2-asbuilt-correctness.md) | As-built correctness | Width/order-aware field model shared by encoder and decoder, `u32` values, cross-byte fields, checksum hook, catalog validation, property tests 1–32 bits, round trips | Nothing — complete | **100%** (Done) |
| [M3](milestones/M3-protocol-transport.md) | Protocol and transport hardening | ISO-TP TX flow control (CTS/WAIT/overflow, BS/STmin), configurable padding, extended addressing, 1–4095 property tests; UDS SessionManager (TesterPresent, `0x78` retry, echo checks, teardown); bus selection on every command; J1979 physical addressing, unknown-PID rejection; emulator FC handshake + S3 timeout, lib+bin | Nothing — complete | **100%** (Done) |
| [M4](milestones/M4-write-safety.md) | Write safety and security access | Preconditions enforced (KOEO, ≥ 12.4 V, no communication DTCs, fail-closed); read-back verification with automatic rollback; dry-run default + `--commit`; full-module snapshots; restore DID whitelist, length checks, fixed module mapping; write rate limiting, BUS ERROR backoff; emulator refusal/rollback knobs; HIL test plan H1–H10 | Real seed/key capture and implementation, hardware validation of access level/key length, HIL rows H1–H2 (successful write reads back identical; induced mismatch rolls back cleanly) | **68%** (In progress — all remaining items need hardware) |
| [M5](milestones/M5-cli-profiles.md) | CLI completeness and profiles | `ecu-info`, `asbuilt list`, `asbuilt diff`; `--output text/json/raw` on all data commands (stable, tested formats); HVAC in `ModuleArg`; PSCM/DSM in `Module::all()` (M3); profile apply rewritten: single adapter connection, VIN guard, atomic all-or-nothing apply with snapshot rollback, per-feature reporting; audit schema v2; AsBuilt/DIDs docs corrected | Nothing — complete | **100%** (Done) |
| [M6](milestones/M6-tui-correctness.md) | TUI correctness | Adapter `connect()` + HS-CAN init before polling; all panels poll on their own intervals with per-panel backoff and error propagation; every advertised field has a data source (MAF, line pressure, solenoids, lighting circuits, blower, camera status, detection confidence, BT device count, module voltage, software versions); `?` help overlay; `e` JSONL export; analytics persistence; status-bar update rate + data-point count; unit tests incl. render smoke tests and an emulator-kill integration test | Nothing — complete | **100%** (Done) |
| [M7](milestones/M7-adapter-platform.md) | Adapter and platform breadth | STI/ATI probing with auto-detection wired into the CLI; generic ELM327 link (HS-CAN only, actionable MS-CAN refusal); STN optional-command fallback; SocketCAN link via raw libc sockets with vcan loopback test; Bluetooth documented unsupported; platform matrix in `../hardware/Adapters.md` | Nothing — code complete; real STN/ELM327 hardware validation deferred to M8/M9 HIL | **100%** (Done — HIL rows open) |
| [M8](milestones/M8-data-completeness.md) | Data completeness and validation | DTC description catalog (~200 SAE J2012 codes) wired into `read-dtc` output; J1979 modes 02 (freeze frame), 05 (O2 monitoring), 06 (monitoring test results), 08 (control operation, core-only by design), 09 CalID/CVN implemented and emulator-tested; M2 property tests already round-trip every catalog feature | Hardware-validated bit positions for all cataloged blocks; 7 new module catalogs with per-module validation records | **47%** (In progress — catalogs need hardware) |
| [M9](milestones/M9-release-readiness.md) | Release readiness | Doc reconciliation complete across README/SPEC/AsBuilt/DIDs/GAP_ANALYSIS/HS-CAN/MS-CAN/UDS/Adapters; `../../CHANGELOG.md`, `../../SECURITY.md`, `RELEASE_CRITERIA.md` (1.0 criteria + residual risks), `Makefile` with release targets, `scripts/install-verify.sh` (clean-target build + run check, fixed missing `--version`); final score review recorded | Full HIL regression on the target vehicle; `PROGRESS.md` ≥90% done gate (blocked by hardware criteria 5–9) | **92%** (In progress — HIL execution remains) |


## Rules

- A milestone is done only when its **exit criteria are demonstrated**, not when the code compiles.
- Every milestone adds tests for the behavior it introduces and updates the score history.
- Hardware-dependent criteria are marked **HIL** and cannot be waived.
- Each milestone lists what it deliberately does **not** cover, to prevent scope creep.
- Re-score `PROGRESS.md` at every milestone exit. Target values above are estimates.

## How to update a milestone

1. Tick checklist items in the same commit that lands the work.
2. Add a row to the milestone's **Evidence log** with date, commit, and proof (test name, HIL record, trace).
3. Add a row to the milestone's **Changelog** and increment its **Version** when scope changes.
4. Set the milestone status in both the file header and the overview table.
5. At exit, add a row to `PROGRESS.md` with the new scores and commit.

## Gap-to-milestone map

| Gap | Milestone |
|---|---|
| Multi-bit encoding, block widths, checksums | M2 |
| Seed/key placeholder, preconditions, snapshots, read-back, restore whitelist | M4 |
| ISO-TP flow control, TesterPresent, `0x78`, bus selection | M3 |
| Emulator write support, integration tests, CI | M1 |
| Catalog coverage, DTC descriptions, missing J1979 modes | M8 |
| Missing CLI commands, profile atomicity | M5 |
| TUI connect/polling/fields/export/errors | M6 |
| Generic ELM327, SocketCAN, capability probing | M7 |
| Doc drift, packaging, release | M9 |

## Suggested next steps

1. Record the M4 hardware capture: a real seed/key exchange and the H1/H2 write-verification runs from the §4.6 HIL plan.
2. Validate the as-built bit positions and any block checksums against the captured dumps.
3. Continue with M5 (CLI/profiles) and M6 (TUI) software work in parallel while hardware access is arranged.
