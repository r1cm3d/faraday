# Faraday

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)

A Rust CLI tool for communicating with the Ford Fusion 2017 SEL via OBD-II. It performs diagnostics and configuration through FORScan-compatible adapters using CAN bus protocols (HS-CAN + MS-CAN).

Named in tribute to Michael Faraday, whose work on electromagnetism underpins all electrical/CAN communication in vehicles. The project aims to partially replace FORScan for scriptable, version-controllable automotive operations while serving as a deep exercise in automotive protocols.

## 🎯 Project Goals

- **Standard diagnostics** — Read DTCs, live data, and vehicle information via SAE J1979
- **Proprietary reads** — Read "as-built" data and Ford-specific DIDs via UDS (ISO 14229)
- **Configuration writes** — Modify as-built blocks with Security Access, including mandatory snapshots and rollback capability
- **Scriptable operations** — Replace manual FORScan workflows with version-controllable CLI commands
- **Reusable library** — Produce a decoupled `faraday-core` library for other projects

## 📊 Project Status

**Last reviewed:** 2026-12-04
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

- **71% built** — the implementation surface exists.
- **48% done / validated** — meets acceptance criteria with evidence.
- **~23 percentage points** are built but not yet trustworthy.
- **~29 percentage points** are missing or only partially implemented.

> The project is approximately **71% built** and **48% validated**. The read-only path is usable; the write path is still experimental and not safe for production use.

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
- 🟠 Not yet validated on hardware: seed/key algorithm, HIL write/rollback runs (see `docs/hardware/HARDWARE_VALIDATION.md` §4.6)

**Operational Requirements:**
Configuration writes require (enforced automatically on every `--commit` write):
- Engine off, ignition in KOEO (Key On Engine Off)
- Battery voltage ≥ 12.4V
- No active communication DTCs

🟠 These preconditions are documented but **not enforced by the CLI yet**. Until they are, treat writes as experimental.

## 🗺️ Development Roadmap

### Phase 1: Read-only HS-CAN (standard OBD-II) 🟡
CLI commands: `read-dtc`, `clear-dtc`, `live <pids>`, `vin`, `freeze-frame`, `obd-monitoring`, `cal-info`
- **Status:** Working core, catalog data pending
- **Done:** `read-dtc` (with SAE J2012 descriptions), `clear-dtc`, `live`, `vin`, freeze frame, OBD monitoring, CalID/CVN against the emulator; physical addressing per module, CAN-bus init on every command, unknown-PID rejection, multi-ECU frame filtering (M3); modes 02/05/06/08 in the core (M8)
- **Missing:** hardware-validated response data, DTC catalog completeness beyond the common codes

### Phase 2: UDS basics, full ISO-TP ✅
CLI commands: `read-did --module <module> <did>`, `session --module <module> extended`
- **Status:** Implemented and emulator-tested (M3)
- **Done:** `0x10`, `0x22`, `0x27`, `0x2E`, `0x3E` with sub-function echo validation; TesterPresent keepalive and S3 session teardown via `SessionManager`; `0x78` retry with bounded attempts and backoff; ISO-TP TX flow control (CTS/WAIT/overflow, BS/STmin), configurable padding, extended addressing, 1–4095-byte property tests; CAN-bus selection on every UDS/J1979 command
- **Missing:** `0x19` ReadDTCInformation (M8), hardware validation of timings

### Phase 3: MS-CAN + as-built reads 🟡
CLI commands: `asbuilt dump`, `asbuilt show`, `asbuilt list`, `asbuilt diff`, `ecu-info`
- **Status:** Structure and reads work; catalog is placeholder data
- **Core library:** 🟡 `faraday-asbuilt` decodes 3 modules with small placeholder catalogs
- **CLI commands:** ✅ `asbuilt dump/show/list/diff` and `ecu-info` implemented with `--output text/json/raw` (M5)
- **MS-CAN support:** ✅ Every UDS and J1979 command path selects the module's bus (M3)
- **Missing:** Hardware-validated DIDs and bit positions, APIM/HVAC/DSM/ABS/RCM/PAM/PSCM catalogs, checksum algorithm confirmation

### Phase 4: Security Access + Write 🟡
CLI commands: `asbuilt write`, `asbuilt snapshot`, `asbuilt restore`
- **Protocol support:** 🟡 UDS `0x27` (SecurityAccess) + `0x2E` (WriteDataByIdentifier) request paths exist
- **Seed→key algorithm:** 🟠 XOR placeholder — **not validated on hardware**
- **Feature-level writes:** 🟡 CLI works; multi-bit fields encode and decode correctly (M2), but the catalog values themselves are placeholders
- **Snapshots:** ✅ Full-module snapshot (every catalogued block) captured before every committed write
- **Rollback:** 🟡 Read-back verification with automatic rollback is implemented and emulator-tested; restore validates snapshot DIDs and lengths against the catalog
- **Dry-run:** ✅ Dry run is the default; real writes require `--commit`
- **Audit logging:** ✅ `~/.local/share/faraday/audit.jsonl` (JSONL, one entry per operation)
- **Safety guards:** ✅ Programming DID block, confirmation, KOEO/voltage/DTC preconditions, write rate limiting, BUS ERROR backoff

### Phase 5: Polish and ergonomics 🟡
Live data TUI, YAML profiles, structured logging, documentation
- **Live data TUI:** ✅ Connects and initializes the adapter, polls every tab on per-panel intervals with backoff, surfaces errors, and all advertised fields are populated (M6)
- **YAML profiles:** ✅ `profile apply` uses one adapter connection, guards the profile VIN against the vehicle, and is all-or-nothing with automatic snapshot rollback (M5)
- **Structured logging:** ✅ Per-command session JSONL (`~/.local/share/faraday/sessions.jsonl`) + versioned audit log + TUI analytics JSONL
- **Documentation:** 🟡 `docs/reference/AsBuilt.md` and `docs/reference/DIDs.md` now match the shipped CLI (M5); other pages still need a reconciliation pass

### Phase 6: Comprehensive Hidden Diagnostic TUI ✅

Transform `faraday-tui` from a basic 5-PID viewer into a professional multi-tab diagnostic interface covering all major vehicle systems reachable via HS-CAN and MS-CAN.

#### 6.1 Multi-Tab Interface Architecture ✅
- Tab-based navigation (number keys `1`–`9`, arrow keys)
- Status bar with connection state, battery voltage, update rate, and data-point count
- Context-sensitive help per tab plus the `?` full-keybinding overlay
- Pause/resume (`p`), data reset (`r`), JSONL export (`e`)
- Adapter `connect()` + HS-CAN initialization before the first poll (M6)

#### 6.2 Engine & Powertrain Dashboard 🟡
Standard OBD-II extensions (PIDs `0x06`–`0x62`):
- Short/long-term fuel trim (both banks)
- Ignition timing advance
- O2 sensor voltages and fuel-air equivalence ratio
- EGR commanded position and error
- Engine fuel rate · driver demand torque · actual torque
- Ford-specific: cylinder misfire counters · engine oil life (UDS DIDs)
- MAF is read via PID `0x10` (M6)

#### 6.3 Transmission Analytics Panel 🟠
TCM UDS reads:
- Current gear vs. commanded gear
- Transmission fluid temperature
- Torque converter slip %
- Shift solenoid status grid (TCM DID `0xDD05`) and line pressure (`0xDD04`) populated (M6)

#### 6.4 Body Systems Monitor (BCM) 🟠
BCM UDS reads:
- Battery voltage under load · alternator duty cycle
- Door ajar bitmask with per-door ASCII diagram
- Lighting circuit health (BCM DID `0x4003`) and HVAC blower speed (`0xB003`) populated (M6)

#### 6.5 Safety Systems Status (ABS / RCM) 🟡
ABS and RCM UDS reads:
- Wheel speeds FL/FR/RL/RR
- Yaw rate and lateral acceleration
- Airbag squib continuity and seatbelt bitmask

#### 6.6 Advanced Driver Assistance (PAM) 🟠
PAM UDS reads:
- Eight ultrasonic sensor distances visualized as proximity gauges
- Backup camera status (PAM DID `0xE002`) and object detection confidence (`0xE003`) populated (M6)

#### 6.7 Climate Control (HVAC) 🟡
HVAC UDS reads:
- Driver/passenger cabin temps (dual-zone)
- Blend door actual vs. commanded %
- Evaporator temp · refrigerant pressure · AC compressor load
- Blower speed read from HVAC DID `0xB003` (M6)

#### 6.8 Communication & Infotainment (APIM) 🟠
APIM UDS reads:
- GPS fix quality and satellite count
- Cellular RSSI
- Bluetooth device count (APIM DID `0xA003`) and software version string populated (M6)

#### 6.9 Vehicle Analytics & History 🟡
In-session computed from live data:
- RPM histogram (idle / cruise / high-load bands)
- Speed distribution
- Estimated fuel consumption (PID `0x5E`)
- Brake and acceleration event counts
- Persistence to `~/.local/share/faraday/analytics.jsonl` (M6)

#### 6.10 System Health Monitoring 🟠
Cross-module status table:
- Last response time per module
- Consecutive timeout count
- Per-module supply voltage (`0x4001`) and software part number (`0xF194`) columns populated round-robin (M6)

#### Technical Implementation ✅
- New `panels/` module tree inside `faraday-tui` (one file per tab)
- Per-panel polling intervals with automatic backoff after repeated failures
- Graceful degradation: failed panels keep their last good data, errors surface in the status bar, TUI never panics (emulator-kill tested)
- Extended PID catalog in `faraday-core::protocol::j1979` (PIDs `0x06`–`0x62`)
- Adapter `connect()`, all-tab background polling, error propagation, and TUI tests landed in M6

**Navigation:** `1`–`9` jump to tabs · `←`/`→` cycle · `p` pause · `r` reset · `e` export · `?` help · `q` quit

## 🚨 Important Disclaimers

- **Vehicle-specific:** Currently supports only Ford Fusion 2017 SEL
- **No firmware reprogramming:** UDS Modes 34/36 are out of scope (high risk)
- **CLI/TUI only:** No GUI planned
- **Experimental writes:** The seed/key algorithm is unvalidated; see [SECURITY](SECURITY.md) and the residual-risk register in [docs/RELEASE_CRITERIA.md](docs/project/RELEASE_CRITERIA.md) before writing anything to a vehicle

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
- `make release`: Build the project (release)
- `make test`: Run tests with all features
- `make fmt`: Format code using rustfmt
- `make clippy`: Run clippy linter
- `make doc`: Build and open documentation
- `make clean`: Clean build artifacts
- `make check`: Check dependencies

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