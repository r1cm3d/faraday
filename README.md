# Faraday

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)
[![CI](https://github.com/r1cm3d/faraday/actions/workflows/ci.yml/badge.svg)](https://github.com/r1cm3d/faraday/actions/workflows/ci.yml)

A Rust CLI tool for communicating with the Ford Fusion 2017 SEL via OBD-II. It performs diagnostics and configuration through FORScan-compatible adapters using CAN bus protocols (HS-CAN + MS-CAN).

Named in tribute to Michael Faraday, whose work on electromagnetism underpins all electrical/CAN communication in vehicles. The project aims to partially replace FORScan for scriptable, version-controllable automotive operations while serving as a deep exercise in automotive protocols.

## 🎯 Project Goals

- **Standard diagnostics** — Read DTCs, live data, and vehicle information via SAE J1979
- **Proprietary reads** — Read "as-built" data and Ford-specific DIDs via UDS (ISO 14229)
- **Configuration writes** — Modify as-built blocks with Security Access, including mandatory snapshots and rollback capability
- **Scriptable operations** — Replace manual FORScan workflows with version-controllable CLI commands
- **Reusable library** — Produce a decoupled `faraday-core` library for other projects

## 📊 Project Status

**Last reviewed:** 2026-12-10
**Method:** weighted, acceptance-criteria completion — not lines of code.

Two numbers are tracked:

- **Built** — the feature exists in some form.
- **Done** — acceptance criteria are met and evidence exists (tests, emulator runs, hardware validation).

The honest headline is **Done**. “Built” is useful context for how much work is written but not yet trustworthy.

| Workstream | Weight | Built | Done | Main remaining work |
|---|---:|---:|---:|---|
| J1979 / OBD-II | 12% | 92% | 80% | Hardware validation of mode responses; DTC catalog completeness grows over time |
| UDS services | 12% | 90% | 75% | `0x19`, hardware validation of keepalive/`0x78` timings |
| ISO-TP transport | 10% | 95% | 85% | Hardware validation of BS/STmin timings and padding on a real adapter |
| Link / adapters / CAN switching | 8% | 90% | 75% | Real STN/ELM327 adapter validation (HIL); Bluetooth remains unsupported |
| As-built model and catalog | 12% | 85% | 70% | Bit positions and checksums need hardware validation; diff/raw output (M5) |
| Write safety and security access | 15% | 75% | 45% | Real seed/key, HIL write/rollback runs, hardware validation of the safety gates |
| CLI and profiles | 8% | 100% | 90% | Complete: all documented commands and flags exist; minor polish deferred to M9 |
| TUI diagnostics | 8% | 95% | 85% | Hardware validation of the new DIDs (M8); render snapshot tests |
| Emulator | 5% | 100% | 100% | Complete: multi-frame with FC handshake, `0x27`/`0x2E`, session/security state with S3 timeout, fault injection, refusal/rollback knobs, configurable scenarios |
| Tests / CI / hardware validation | 6% | 90% | 75% | HIL validation |
| Docs and packaging | 4% | 95% | 70% | Re-review at 1.0 after HIL; release publishing |
| **Total** | **100%** | **90%** | **74%** | |

### Summary

- **90% built** — the implementation surface exists.
- **74% done / validated** — meets acceptance criteria with evidence.
- **~16 percentage points** are built but not yet trustworthy (hardware-unvalidated data paths).
- **~26 percentage points** are missing or partial (hardware validation, catalog data).

> All M1–M9 software scope is complete and CI-green. What separates the project from 1.0 is vehicle time: seed/key capture, HIL write validation, and catalog validation — tracked in the [validation log](docs/hardware/HARDWARE_VALIDATION_LOG.md). The read-only path is usable; the write path is still experimental and not safe for production use.

### Status legend

| Symbol | Meaning |
|---|---|
| ✅ | Done — 90–100% validated |
| 🟡 | Implemented — 60–89% built, partial validation |
| 🟠 | Partial — 25–59% built |
| 🔴 | Missing — 0–24% built |

### How scores move

1. An item is only “done” when its acceptance criteria are met, not when code exists.
2. Hardware validation is a separate gate for writes, seed/key, CAN switching, and adapter initialization.
3. An item cannot exceed 75% without an automated or emulator test.
4. A write-path item cannot reach 100% without real-vehicle validation and rollback proof.
5. Partial implementations are capped at 50% unless the happy path is complete and tested.
6. Update the review date and commit hash whenever this table changes.

The remaining distance to 1.0 is tracked as the residual-risk register in [`docs/project/RELEASE_CRITERIA.md`](docs/project/RELEASE_CRITERIA.md). Score history and the full rubric are kept in [`docs/project/PROGRESS.md`](docs/project/PROGRESS.md), and the plan to close the gaps is in [`docs/project/MILESTONES.md`](docs/project/MILESTONES.md) with per-milestone evidence logs under [`docs/project/milestones/`](docs/project/milestones/).

## 🚗 Vehicle Support

**Target Vehicle:** Ford Fusion 2017 SEL (Brazilian/Mercosur market, assembled in Hermosillo)

**Supported Adapters:**
- Primary: Vgate vLinker FS USB (STN — full support incl. MS-CAN switching; auto-detected)
- Generic ELM327-compatible adapters (HS-CAN only; auto-detected with an actionable MS-CAN refusal)
- Linux SocketCAN interfaces (`can0`/`vcan0`, raw AF_CAN)
- Bluetooth adapters: unsupported (documented in `docs/hardware/Adapters.md`)

**CAN Bus Architecture:**
- **HS-CAN** (500 kbps): PCM, TCM, ABS, RCM, PSCM - pins 6/14
- **MS-CAN** (125 kbps): BCM, IPC, APIM, HVAC, DSM, PAM - pins 3/11

## 🏗️ Architecture

The project follows a strict 5-layer architecture:

```
┌─────────────────────────────────────────────────────────┐
│  CLI Layer (faraday-cli) — Command parsing with clap   │
├─────────────────────────────────────────────────────────┤
│  Command Layer — High-level operations                 │
│  ReadDTCs, ReadAsBuilt, WriteAsBuilt, etc.             │
├─────────────────────────────────────────────────────────┤
│  Protocol Layer — J1979 (OBD-II) + UDS (ISO 14229)    │
├─────────────────────────────────────────────────────────┤
│  Transport Layer — ISO-TP (ISO 15765-2) over CAN       │
├─────────────────────────────────────────────────────────┤
│  Link Layer — ELM327 AT commands and SocketCAN         │
└─────────────────────────────────────────────────────────┘
```

## 📚 Technical Documentation

Understanding Ford vehicle diagnostics requires knowledge of various automotive protocols, bus architectures, and diagnostic concepts. The following documentation provides detailed explanations of the technical terms and concepts used throughout this project:

### System and Architecture
- **[SPEC](docs/SPEC.md)** - Technical specification: vehicle context, protocol model, safety design
- **[Architecture](docs/ARCHITECTURE.md)** - arc42-style architecture documentation
- **[Data Flow](docs/DATA_FLOW.md)** - Byte-level sequence diagrams for the four major operation flows

### Vehicle and Protocol Reference (`docs/reference/`)
- **[DTCs](docs/reference/DTCs.md)** - Diagnostic Trouble Codes: standardized fault codes stored in vehicle modules
- **[As-Built](docs/reference/AsBuilt.md)** - Configuration data that defines vehicle feature behavior and settings
- **[DIDs](docs/reference/DIDs.md)** - Data Identifiers used to access specific data within vehicle modules
- **[UDS](docs/reference/UDS.md)** - Unified Diagnostic Services (ISO 14229): advanced diagnostic protocol
- **[FORScan](docs/reference/FORScan.md)** - Popular Ford diagnostic software and its relationship to Faraday
- **[HS-CAN](docs/reference/HS-CAN.md)** - High-Speed CAN bus: powertrain modules (PCM, TCM, ABS, RCM, PSCM) via pins 6/14
- **[MS-CAN](docs/reference/MS-CAN.md)** - Medium-Speed CAN bus: body control modules (BCM, IPC, APIM, HVAC, DSM, PAM) via pins 3/11
- **[ADRs](docs/reference/adr/)** - Architecture decision records

### Hardware (`docs/hardware/`)
- **[Adapters](docs/hardware/Adapters.md)** - OBD-II adapters and their differences, compatibility requirements
- **[Validation Guide](docs/hardware/HARDWARE_VALIDATION.md)** - Physical setup, adapter detection, emulator rehearsal, troubleshooting
- **[Validation Log](docs/hardware/HARDWARE_VALIDATION_LOG.md)** - On-vehicle validation status board and per-validation runbooks

### Project (`docs/project/`)
- **[Milestones](docs/project/MILESTONES.md)** - Milestone plan with per-checkpoint status detail
- **[Progress](docs/project/PROGRESS.md)** - Weighted score rubric and score history
- **[Release Criteria](docs/project/RELEASE_CRITERIA.md)** - 1.0 exit criteria and residual-risk register
- **[Evidence logs](docs/project/milestones/)** - One versioned evidence log per milestone

Each reference document is written specifically for the **Ford Fusion 2017 SEL** context and explains how these concepts apply to the Faraday project's implementation.

### Root Governance Documents
- **[CHANGELOG](CHANGELOG.md)** - Release notes per milestone
- **[SECURITY](SECURITY.md)** - Write-safety design, known limits, and reporting

### Workspace Structure

```
faraday/
├── Cargo.toml              # [workspace]
├── crates/
│   ├── faraday-core/       # Core library: link + transport + protocol + commands
│   ├── faraday-cli/        # CLI binary (clap), produces `faraday` executable
│   ├── faraday-asbuilt/    # As-built blocks catalog (data-only)
│   ├── faraday-tui/        # Live data viewer (ratatui)
│   └── faraday-emu/        # PTY-based ECU emulator, produces `faraday-emu` executable
├── docs/
│   ├── SPEC.md             # Technical specification
│   ├── ARCHITECTURE.md     # Architecture documentation
│   ├── reference/          # Vehicle and protocol knowledge + ADRs
│   ├── hardware/           # Adapter docs, validation guide and log
│   └── project/            # Milestones, progress, release criteria, evidence logs
└── CHANGELOG.md, SECURITY.md
```

## ✏️ Phase 4 Commands — Security Access + Write

> 🟠 **Experimental.** The commands below enforce write preconditions, verify every write by read-back, and roll back on mismatch — but the seed/key exchange itself is still an unvalidated placeholder. Do not use real writes on a vehicle you care about yet. See [Project Status](#-project-status).

```bash
# Capture an as-built snapshot before making changes
faraday --adapter /tmp/faraday-dev asbuilt snapshot --module bcm
faraday --adapter /tmp/faraday-dev asbuilt snapshot --module bcm --output ./my_backup.json

# Preview a write without touching the vehicle (dry run is the default)
faraday --adapter /tmp/faraday-dev asbuilt write --module bcm --feature drl_enabled --value true

# Write a feature value (runs KOEO/voltage/DTC preconditions, captures a full-module
# snapshot, verifies the write by read-back, and rolls back on mismatch)
faraday --adapter /tmp/faraday-dev asbuilt write --module bcm --feature drl_enabled --value true --commit
faraday --adapter /tmp/faraday-dev asbuilt write --module ipc --feature speed_units --value mph --commit --yes

# Restore all blocks from a snapshot file (also dry-run by default)
faraday --adapter /tmp/faraday-dev asbuilt restore ~/.local/share/faraday/snapshots/bcm_2026-05-10T14-30-00Z.json --commit
```

**Supported value formats:**
- Boolean features: `true`/`false`, `on`/`off`, `1`/`0`, `enabled`/`disabled`
- Enumerated features: value name (case-insensitive) or numeric key
- Numeric features: integer within the feature's defined range

Each write appends an entry to `~/.local/share/faraday/audit.jsonl`.

## 🛡️ Safety Features

**Write Operation Safety (current state):**
- ✅ Mandatory full-module snapshot before any write operation
- ✅ Write preconditions enforced: KOEO (engine off), battery ≥ 12.4 V, no active communication DTCs
- ✅ Every write verified by read-back; automatic rollback to the original bytes on mismatch
- ✅ Dry-run by default; real writes require an explicit `--commit`
- ✅ Validation against known blocks in `faraday-asbuilt` (restore DID whitelist + length checks)
- ✅ Blocks writes to programming DIDs (`F1xx`, `F0xx`)
- ✅ Interactive confirmation, `--yes` for scripts
- ✅ Write rate limiting (≥ 250 ms between writes) and BUS ERROR backoff on reads
- ✅ Audit logging in `~/.local/share/faraday/audit.jsonl`
- 🟠 Not yet validated on hardware: seed/key algorithm, HIL write/rollback runs (runbooks in `docs/hardware/HARDWARE_VALIDATION_LOG.md`)

**Operational Requirements:**
Configuration writes require (enforced automatically on every `--commit` write):
- Engine off, ignition in KOEO (Key On Engine Off)
- Battery voltage ≥ 12.4V
- No active communication DTCs

🟠 The seed/key algorithm is an unvalidated placeholder, so real writes stop at security access (NRC `0x35`) until the M4-S1 capture lands. Treat writes as experimental.

## 🗺️ Project Status by Milestone

The original phase-based roadmap was superseded by the milestone plan — see
[MILESTONES.md](docs/project/MILESTONES.md) for the full per-checkpoint detail
and each milestone's evidence log under [`docs/project/milestones/`](docs/project/milestones/).

| ID | Milestone | Status | Remaining |
|---|---|---|---|
| M1 | Verification harness (emulator, fixtures, CI) | ✅ 100% | — |
| M2 | As-built model correctness | ✅ 100% | — |
| M3 | Protocol/transport hardening | ✅ 100% | — |
| M4 | Write safety & security access | 🟡 68% | Real seed/key capture; HIL rows H1–H2 |
| M5 | CLI completeness & profiles | ✅ 100% | — |
| M6 | TUI correctness | ✅ 100% | — |
| M7 | Adapter & platform breadth | ✅ 100% | Real STN/ELM327 validation (HIL rows open) |
| M8 | Data completeness | 🟡 47% | Catalog capture, FORScan cross-validation, checksum confirmation |
| M9 | Release readiness | 🟡 92% | Full HIL regression on the target vehicle |

### The nine-tab diagnostic TUI

`faraday-tui` covers engine & powertrain (fuel trims, timing, misfire
counters), transmission (gear, fluid temp, torque-converter slip, solenoids),
body systems (battery, alternator, door status), safety (wheel speeds, yaw,
squib/seatbelt continuity), ADAS (eight ultrasonic parking sensors), climate
(zone temps, blend doors), infotainment (GPS, cellular RSSI), in-session
analytics (RPM histogram, fuel consumption), and per-module system health —
every advertised field is backed by a real PID or UDS read (M6). Navigate
with `1`–`9`, pause with `p`, export JSONL with `e`, help with `?`.

### What remains is vehicle time

1. **Seed/key capture** (M4-S1) — replace the XOR placeholder, known-answer test
2. **HIL rows H1–H10** (M4/M9) — write verification and rollback on the real ECU
3. **Catalog validation** (M8) — real dumps, bit positions, checksums, 7 new modules
4. **The ≥90%-done 1.0 gate** (M9) — unlocks automatically once 1–3 are recorded

Steps, commands, and expected results for every item:
the [validation log](docs/hardware/HARDWARE_VALIDATION_LOG.md).

## 🚨 Important Disclaimers

- **Vehicle-specific:** Currently supports only Ford Fusion 2017 SEL
- **No firmware reprogramming:** UDS Modes 34/36 are out of scope (high risk)
- **CLI/TUI only:** No GUI planned
- **Experimental writes:** The seed/key algorithm is unvalidated; see [SECURITY](SECURITY.md) and the residual-risk register in [Release Criteria](docs/project/RELEASE_CRITERIA.md) before writing anything to a vehicle

## 🔧 Development

### Build and Test

```bash
make build        # debug build
make test         # full test suite
make lint         # clippy -D warnings
make release      # release artifacts (faraday + faraday-emu)
make emu          # start the emulator with a symlink at /tmp/faraday-dev
./scripts/install-verify.sh   # clean-target-dir release build + run check
```

### ECU Emulator

`faraday-emu` is a standalone process that creates a virtual serial port (PTY) and speaks the full ELM327/STN text protocol. It exercises the **complete 5-layer stack** — including `VLinkerFs`, baud rate configuration, and AT/STN command parsing — identical to a real adapter. No OBD-II adapter or vehicle connection is required.

It reassembles multi-frame requests, tracks diagnostic session and security access, accepts `0x27` seed/key and `0x2E` writes (with in-memory block state), and can inject transport faults. Write, restore, and profile paths are covered end to end by `crates/faraday-cli/tests/emulator_integration.rs`.

```bash
# Terminal 1 — start the emulator (prints slave device path, creates symlink)
faraday-emu --link /tmp/faraday-dev

# Terminal 2 — connect as if it were real hardware
faraday --adapter /tmp/faraday-dev vin
faraday --adapter /tmp/faraday-dev read-dtc
faraday --adapter /tmp/faraday-dev live 0C,05,0D
faraday --adapter /tmp/faraday-dev read-did --module pcm F190
faraday --adapter /tmp/faraday-dev session --module pcm extended
faraday --adapter /tmp/faraday-dev asbuilt write --module bcm \
  --feature drl_enabled --value false --yes
```

Omit `--link` to use the raw `/dev/pts/N` path printed on stdout. The emulator removes the symlink automatically on Ctrl-C or SIGTERM.

**Scenario and fault options:**

```bash
# Override values directly
faraday-emu --link /tmp/faraday-dev --vin 3FA6P0H7XHR123456 --rpm 2500 --voltage 12.6

# Or load them from a scenario file (YAML; JSON is accepted)
faraday-emu --link /tmp/faraday-dev --scenario examples/emulator-scenario.yml

# Inject faults: none, timeout, negative, pending, bus-error
faraday-emu --link /tmp/faraday-dev --fault timeout
```

Command-line flags take precedence over scenario-file values. The default VIN is `1FA6P8TH5H5123456`; RPM and voltage are jittered per reading around the configured base (800 rpm and 14.1 V). Deterministic read exchanges are replayed from `tests/fixtures/`.

### Prerequisites

- Rust 1.70 or higher
- Cargo (included with Rust)

### Using Makefile

The project includes a `Makefile` for common development tasks.

Run `make help` to see available targets.

```bash
make help
```

Common commands:

- `make build`: Build the project (dev)
- `make build/release`: Build the project (release)
- `make release`: Produce release artifacts (`faraday` + `faraday-emu`)
- `make release/verify`: Release build + run check
- `make test`: Run tests with all features
- `make lint`: Run clippy with warnings as errors
- `make fmt` / `make fmt/check`: Format code / verify formatting
- `make doc`: Build documentation
- `make emu`: Start the emulator with a symlink at `/tmp/faraday-dev`
- `make deps`: Install build dependencies (libudev)
- `make clean`: Clean build artifacts

If you prefer using `cargo` directly:

- Build: `cargo build --release`
- Test: `cargo test --all-features`
- Format: `cargo fmt`
- Lint: `cargo clippy -- -D warnings`
- Documentation: `cargo doc --no-deps`

## 📄 License

This project is licensed under either of:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)