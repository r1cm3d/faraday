# Faraday Milestones

This document is the index for the milestone plan. Each milestone has its own versioned checklist under `docs/milestones/`, with scope, exit criteria, an evidence log, and a changelog. Progress is tracked in git and in [`PROGRESS.md`](PROGRESS.md), not in an external issue tracker.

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
| [M3](milestones/M3-protocol-transport.md) | Protocol and transport hardening | Not started | L | M1 | No | ~55% |
| [M4](milestones/M4-write-safety.md) | Write safety and security access | Not started | L | M1–M3 | **Yes** | ~65% |
| [M5](milestones/M5-cli-profiles.md) | CLI completeness and profiles | Not started | M | M2, M4 | No | ~69% |
| [M6](milestones/M6-tui-correctness.md) | TUI correctness | Not started | M | M1, M3 | No | ~73% |
| [M7](milestones/M7-adapter-platform.md) | Adapter and platform breadth | Not started | M | M3 | Partial | ~77% |
| [M8](milestones/M8-data-completeness.md) | Data completeness and validation | Not started | L | M2 | **Yes** | ~81% |
| [M9](milestones/M9-release-readiness.md) | Release readiness | Not started | M | All | **Yes** | ≥90% |

Critical path: **M1 → M2 → M3 → M4**. Hardware access for M4 and M8 is the longest lead item and should be scheduled before M3 finishes.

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

1. Record the M4 hardware capture: a real seed/key exchange and a full BCM block dump.
2. Harden the transport (M3): TX flow control, TesterPresent keepalive, `0x78` retry, bus selection per command.
3. Validate the as-built bit positions and any block checksums against the captured dumps.
4. Add the write-safety layer (M4) behind the now-correct encoder.
