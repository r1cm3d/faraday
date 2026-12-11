# Hardware Validation Log (HIL Memory File)

> Companion to [HARDWARE_VALIDATION.md](HARDWARE_VALIDATION.md) (the how-to
> guide). This file tracks **what has been validated on the vehicle and what
> still is pending** — check it before planning any garage session.

This file is the **single source of truth for on-vehicle validation state**.
It is structured so Claude can read it after every garage session, tick off
completed validations, propagate the results into the milestone evidence logs
(`docs/project/milestones/`), the score history (`../project/PROGRESS.md`), and — when the
seed/key capture succeeds — implement the real algorithm.

**How to use it:**

1. The operator performs a garage session following the runbooks below and
   records raw outcomes (the **Record** tables) — paste console output or
   fill fields, imperfect notes are fine.
2. Claude then: ticks the step checkboxes, sets the **Status Board** entry
   (`PASS` / `FAIL` / `ATTEMPTED`), copies evidence into the owning
   milestone's evidence log, re-scores `../project/PROGRESS.md`, and — for M4-S1 —
   implements the real seed→key algorithm with a known-answer test.
3. Status values: `PENDING` → `ATTEMPTED` (notes) → `PASS` / `FAIL`.
   A `FAIL` stays visible with its analysis; nothing is deleted.

**Rules that apply to every session:**

- Run the emulator rehearsal first (`HARDWARE_VALIDATION.md`
  §Phase 3 Track A) — every command below must already work against
  `faraday-emu` before touching the car.
- KOEO only (engine off), battery ≥ 12.4 V, no communication DTCs, parking
  brake on. Writes only when the specific runbook says so.
- Capture everything with `-vvv` (trace) into a log file:
  `faraday --adapter <dev> -vvv <cmd> 2> hil-<date>-<id>.log` — the ISO-TP
  frames in that log are the evidence for seed/key capture (M4-S1) and
  verification timing (M4-H1).
- Redact the VIN when sharing logs publicly.

---

## Status Board

| ID | Milestone | Validation | Status | Date | Notes |
|---|---|---|---|---|---|
| M4-S1 | M4 | Seed/key capture + algorithm confirmation | PENDING | — | Blocks all writes trust |
| M4-H1 | M4 | Successful write reads back identical | PENDING | — | |
| M4-H2 | M4 | Read-back verification executes on real ECU | PENDING | — | Forced-mismatch stays emulator-validated |
| M4-H3 | M4 | Engine-running refusal | PENDING | — | |
| M4-H4 | M4 | Low-battery refusal | PENDING | — | |
| M4-H5 | M4 | Communication-DTC refusal | PENDING | — | Only if a U-code can be arranged |
| M4-H6 | M4 | Restore rejects foreign DIDs | PENDING | — | Quick check |
| M4-H7 | M4 | Restore rejects wrong block length | PENDING | — | Quick check |
| M4-H8 | M4 | Full-module snapshot completeness | PENDING | — | |
| M4-H9 | M4 | Write rate limiting ≥ 250 ms | PENDING | — | From `-vvv` timestamps |
| M4-H10 | M4 | BUS ERROR backoff | PENDING | — | Emulator-validated; optional on HW |
| M7-A1 | M7 | vLinker FS (STN) real-adapter validation | PENDING | — | Incl. 10-min live stream |
| M7-A2 | M7 | Generic ELM327 real-adapter validation | PENDING | — | If a second adapter is available |
| M7-A3 | M7 | SocketCAN on real bus/gateway | PENDING | — | Optional |
| M8-C1 | M8 | BCM catalog capture + validation record | PENDING | — | |
| M8-C2 | M8 | IPC catalog capture + validation record | PENDING | — | |
| M8-C3 | M8 | PCM catalog capture + validation record | PENDING | — | |
| M8-C4 | M8 | FORScan cross-validation of feature values | PENDING | — | |
| M8-C5 | M8 | Checksum algorithm confirmation | PENDING | — | |
| M8-C6 | M8 | Discovery capture for 7 missing modules | PENDING | — | APIM/HVAC/DSM/ABS/RCM/PAM/PSCM |
| M9-R1 | M9 | Full HIL regression, one session end-to-end | PENDING | — | Runs after everything above passes |

---

## Session Setup (run once per garage session)

**Goal:** a working, logged connection before any validation step.

- [ ] Laptop: build the release binaries — `make release/verify`
      (expect `faraday 0.1.0` and `faraday-emu 0.1.0`).
- [ ] Adapter connected to the vehicle OBD-II port and to the laptop.
- [ ] Device path identified (`ls -la /dev/ttyUSB* /dev/ttyACM*`; dialout
      group membership verified).
- [ ] Vehicle: parking brake on, ignition **KOEO** (engine off), no chargers
      connected unless the runbook says otherwise.
- [ ] Smoke test (read-only):
      `faraday --adapter <dev> -vvv vin 2> hil-$(date +%Y%m%d)-smoke.log`
      → expect `VIN: 1FA6P8TH5H5123456` (or the real vehicle VIN), exit 0.
- [ ] Record the session header in the Session Record below.

**Session Record** (fill per session):

| Field | Value |
|---|---|
| Date | |
| VIN (last 6) | |
| Adapter model + firmware | |
| faraday version | |
| Log files | |

---

## M4 — Write Safety and Security Access

> **Before any write-capable session:** M4-S1 must be captured and the real
> seed/key algorithm implemented. Until then, write attempts fail at security
> access (NRC `0x35`) — that failure is itself the M4-S1 evidence.

### M4-S1 — Seed/Key Capture and Algorithm Confirmation

**Purpose:** the Ford seed→key algorithm in `seed_key.rs` is a placeholder
(`seed XOR 0xB3CA_4057`). This capture produces real (seed, key) pairs so the
real algorithm can be implemented and locked with a known-answer test.

**Prerequisites:** session setup done; vehicle KOEO; `drl_enabled` current
value noted (`faraday asbuilt show --module bcm --feature drl_enabled`).

**Steps:**

- [ ] 1. Start the capture:
      `faraday --adapter <dev> -vvv asbuilt write --module bcm --feature drl_enabled --value false --commit --yes 2> hil-s1-attempt1.log`
- [ ] 2. From the log, extract the security-access exchange. Look for the
      frame lines containing service `0x27`:
      - `grep -n "STPX H:726" hil-s1-attempt1.log` — the request whose hex
        begins `032701` is the **seed request**; the following
        `Received response`/`STRX` line beginning `72E,086701` carries the
        **4-byte seed**.
      - The later request beginning `042702` carries the **key** faraday sent.
- [ ] 3. Record the outcome:
      - Write finished with `verified by read-back` → the placeholder
        algorithm was **accepted** (surprising but valuable) → record
        (seed, key) and go to step 5.
      - Write failed with NRC `0x35` (invalid key) → expected case → record
        (seed, attempted-key) and continue.
- [ ] 4. Repeat steps 1–3 **at least 3 times** (each exchange yields a fresh
      seed; `hil-s1-attempt2.log`, `attempt3.log`). If all attempts return
      `0x35`, also try one exchange after a 10 s pause and one after re-entering
      the extended session (`faraday session --module bcm extended`).
- [ ] 5. Fill the Record table below and stop — **do not iterate candidate
      algorithms at the car**. The pairs are enough for offline analysis;
      Claude will implement the real algorithm + known-answer test afterwards.

**Expected results:** ≥ 3 logged (seed, key) exchanges; each attempt ends in
either `verified by read-back` (algorithm accepted) or NRC `0x35`.

**Pass criteria:** ≥ 3 complete exchanges captured with the exact frame hex.

**Record:**

| Field | Value |
|---|---|
| Attempts | |
| Placeholder accepted? (yes/no) | |
| Pairs (seed hex → key hex, per attempt) | |
| NRCs observed | |
| Log files | |

---

### M4-H1 — Successful Write Reads Back Identical

**Purpose:** exit criterion H1 — a real ECU write verified by read-back.

**Prerequisites:** M4-S1 done **and** the real algorithm implemented
(until then, writes may fail at security access — that failure itself is
recorded under M4-S1, not here).

**Steps:**

- [ ] 1. Baseline: `faraday asbuilt show --module bcm --feature unlock_beeps`
      (note the value, e.g. `Single Beep`).
- [ ] 2. `faraday asbuilt snapshot --module bcm --output ./hil-bcm-baseline.json`
- [ ] 3. `faraday --adapter <dev> -vvv asbuilt write --module bcm --feature unlock_beeps --value 2 --commit --yes 2> hil-h1.log`
- [ ] 4. Verify: output contains `Write complete (verified by read-back)`;
      `asbuilt show` now reports `Double Beep (raw: 2)`.
- [ ] 5. Physical check: lock/unlock with the key fob — count the beeps (2).
- [ ] 6. Restore: `faraday asbuilt restore ./hil-bcm-baseline.json --commit --yes`
      → `asbuilt show` back to the original value; fob beeps return to baseline.

**Expected results:** step 3 succeeds with `verified by read-back`; audit log
(`~/.local/share/faraday/audit.jsonl`) has `"dry_run":false,"result":"ok"`;
physical behavior matches; restore returns the original behavior.

**Pass criteria:** all of the above, plus the `0x2E`/`0x22` frame pairs
matching byte-for-byte in `hil-h1.log`.

**Record:**

| Field | Value |
|---|---|
| Written value confirmed physically? | |
| Read-back log line present? | |
| Audit record ok? | |
| Restore returned baseline? | |
| Log file | |

---

### M4-H2 — Read-Back Verification Executes on the Real ECU

**Purpose:** prove the verification check runs against real ECU data. A forced
mismatch is not deterministically injectable on hardware (the emulator covers
that path — see the M4 evidence log); what we validate here is that the
`0x2E` write is followed by a real `0x22` read-back whose bytes match the
written block.

**Steps:**

- [ ] 1. Reuse (or produce) the `hil-h1.log` from M4-H1.
- [ ] 2. Extract the write sequence:
      `grep -E "STPX H:726|726,0|72E," hil-h1.log`
- [ ] 3. Identify in order: `0x2E` write request (`042E07 01…`), positive
      `6E` echo, then the `0x22 07 01` read-back request and the `0x62 07 01`
      response carrying the written bytes.

**Expected results:** the log shows `0x2E` → `6E` → `0x22` → `0x62` with the
response data equal to the written block.

**Pass criteria:** the full sequence is present and byte-matched.

**Record:**

| Field | Value |
|---|---|
| Sequence found? | |
| Data byte-matched? | |
| Log file | |

---

### M4-H3 — Engine-Running Refusal

**Steps:**

- [ ] 1. Start the engine, let it idle.
- [ ] 2. `faraday --adapter <dev> asbuilt write --module bcm --feature drl_enabled --value true --commit --yes`
- [ ] 3. Expect failure; the message contains `engine is running at … rpm`.
- [ ] 4. Confirm no session was left open: run
      `faraday read-dtc --module bcm` (must succeed normally).
- [ ] 5. Shut the engine off (return to KOEO).

**Expected results:** refusal naming the running engine; no write attempted.

**Pass criteria:** refusal message present; exit code non-zero.

**Record:**

| Field | Value |
|---|---|
| Refusal message | |
| Follow-up read OK? | |

---

### M4-H4 — Low-Battery Refusal

**Steps:**

- [ ] 1. KOEO, engine off. Discharge below 12.4 V: headlights on high beam for
      a few minutes; confirm with a multimeter at the OBD port pin 16/4/5.
- [ ] 2. `faraday live 42 --module pcm` — note the interpreted system voltage
      (PID 0x42; expect ≈ 12.3 V matching the multimeter).
- [ ] 3. `faraday asbuilt write --module bcm --feature drl_enabled --value true --commit --yes`
- [ ] 4. Expect refusal containing `below the 12.4 V minimum`.
- [ ] 5. Recharge / restore voltage afterwards.

**Expected results:** refusal naming the voltage; no write attempted.

**Pass criteria:** refusal message present and matches the multimeter reading.

**Record:**

| Field | Value |
|---|---|
| Multimeter V | |
| faraday V | |
| Refusal message | |

---

### M4-H5 — Communication-DTC Refusal (only if arrangeable)

**Steps:**

- [ ] 1. If the vehicle has a stored U-code (check with FORScan or a scan
      tool), run `faraday asbuilt write --module bcm --feature drl_enabled --value true --commit --yes`.
- [ ] 2. Expect refusal naming the U-code.
- [ ] 3. If no U-code can be arranged, mark `SKIPPED (no U-code available)`
      — the refusal path is emulator-tested.

**Pass criteria:** refusal names the U-code, or the skip is recorded.

**Record:**

| Field | Value |
|---|---|
| U-code present? | |
| Refusal message | |

---

### M4-H6 / M4-H7 — Restore Whitelist Refusals (quick checks)

**Steps:**

- [ ] 1. Craft a doctored snapshot locally (copy any saved snapshot, change
      one block's `did` to a value outside the catalog, e.g. `29249`).
- [ ] 2. `faraday asbuilt restore ./doctored.json` → expect
      `not in the … catalog` refusal **before** any vehicle traffic.
- [ ] 3. Craft a snapshot whose block length mismatches `expected_len`.
- [ ] 4. `faraday asbuilt restore ./short.json` → expect
      `catalog expects …` refusal.

**Expected results:** both refusals without touching the vehicle.

**Pass criteria:** both messages present; exit codes non-zero.

**Record:**

| Field | Value |
|---|---|
| H6 refusal seen? | |
| H7 refusal seen? | |

---

### M4-H8 — Full-Module Snapshot Completeness

**Steps:**

- [ ] 1. `faraday asbuilt write --module bcm --feature drl_enabled --value true --commit --yes`
- [ ] 2. Open the newest file in `~/.local/share/faraday/snapshots/`.
- [ ] 3. Compare: number of `blocks` entries equals the catalogued BCM block
      count (`faraday asbuilt list --module bcm | grep block | sort -u`).
- [ ] 4. Repeat for IPC and PCM if desired.

**Expected results:** every catalogued BCM block present with data.

**Pass criteria:** block counts match.

**Record:**

| Field | Value |
|---|---|
| Blocks in snapshot | |
| Blocks in catalog | |

---

### M4-H9 — Write Rate Limiting ≥ 250 ms

**Steps:**

- [ ] 1. Create a profile with two BCM features:
      `modules:\n  bcm:\n    drl_enabled: false\n    unlock_beeps: 2`
- [ ] 2. `faraday --adapter <dev> -vvv profile apply ./two.yaml --commit --yes 2> hil-h9.log`
- [ ] 3. From the log timestamps, extract the two `0x2E` writes:
      `grep -E "STPX H:726" hil-h9.log` — compare the trace timestamps.

**Expected results:** ≥ 250 ms between the consecutive write frames.

**Pass criteria:** spacing ≥ 250 ms (allow ±20 ms timer slop).

**Record:**

| Field | Value |
|---|---|
| Measured spacing (ms) | |

---

### M4-H10 — BUS ERROR Backoff (optional on hardware)

Hard to induce on a healthy adapter. If available: a glitch adapter or
disconnecting/reconnecting the USB mid-read. Otherwise record
`SKIPPED (emulator-validated — see M4 evidence)`.

**Record:**

| Field | Value |
|---|---|
| Attempted? | |
| Result | |

---

## M7 — Real Adapter Validation

### M7-A1 — vLinker FS (STN) on Real Hardware

**Steps:**

- [ ] 1. Connect the vLinker FS via USB; confirm detection in the log:
      `faraday --adapter <dev> -vv vin 2> hil-a1-detect.log` → look for
      `Detected STN adapter: … (STN command set: HS-CAN + MS-CAN switching)`.
- [ ] 2. `faraday vin` → correct VIN.
- [ ] 3. `faraday read-dtc --module pcm` and `--module tcm` → clean or
      decoded DTC list.
- [ ] 4. `faraday live 0C,0D,05 --module pcm --interval 1000` for **10
      minutes** (Phase-1 acceptance): no errors, plausible RPM values.
- [ ] 5. `faraday session --module pcm extended` then wait 60 s and run
      `faraday read-did --module pcm F190` (Phase-2 acceptance: keepalive held
      the session).
- [ ] 6. MS-CAN: `faraday read-did --module bcm F101 --output raw` → `01`.
- [ ] 7. `faraday ecu-info --module pcm` → part numbers populated.

**Expected results:** every step succeeds; the 10-minute stream is stable.

**Pass criteria:** all steps green with logs retained.

**Record:**

| Field | Value |
|---|---|
| Detection line | |
| 10-min stream clean? | |
| Session held 60 s? | |
| MS-CAN BCM read OK? | |

---

### M7-A2 — Generic ELM327 on Real Hardware (if a second adapter exists)

**Steps:**

- [ ] 1. Connect the ELM327 adapter; `faraday --adapter <dev> -vv vin 2> hil-a2-detect.log`
      → expect `Detected ELM327 adapter: … (ELM327 command set: HS-CAN only)`.
- [ ] 2. `faraday vin` → correct VIN (physical path, not STN).
- [ ] 3. `faraday read-did --module pcm F190 --output raw` → VIN hex.
- [ ] 4. `faraday read-did --module bcm 0701` → expect the actionable refusal
      `MS-CAN switching requires an STN-based adapter`.

**Expected results:** auto-detection selects the ELM327 driver; HS-CAN works;
MS-CAN refuses with the documented message.

**Pass criteria:** all four behaviors observed. If no second adapter exists,
record `SKIPPED (no ELM327 hardware)` — the emulator path covers the logic.

**Record:**

| Field | Value |
|---|---|
| Detection line | |
| VIN over ELM327 correct? | |
| MS-CAN refusal seen? | |

---

### M7-A3 — SocketCAN on a Real Bus/Gateway (optional)

**Steps:**

- [ ] 1. If a SocketCAN gateway touching the vehicle bus is available:
      bind the faraday SocketCAN link to it and repeat `vin`.
- [ ] 2. Otherwise record `SKIPPED (no SocketCAN gateway)` — the `vcan0`
      loopback test already passes in CI.

**Record:**

| Field | Value |
|---|---|
| Attempted? | |
| Result | |

---

## M8 — Catalog Capture and Validation

Capture everything to a `hil/<date>/` folder; the files become the permanent
validation records.

### M8-C1 / C2 / C3 — BCM, IPC, PCM Catalog Capture

**Steps (identical per module, repeat for `bcm`, `ipc`, `pcm`):**

- [ ] 1. Full-module snapshot:
      `faraday asbuilt snapshot --module <m> --output ./hil/<date>/<m>-snapshot.json`
- [ ] 2. Feature values: `faraday asbuilt list --module <m> > ./hil/<date>/<m>-features.txt`
- [ ] 3. Identification: `faraday ecu-info --module <m> > ./hil/<date>/<m>-ecuinfo.txt`
      (software part number = firmware for the validation record).
- [ ] 4. VIN cross-check: `faraday read-did --module <m> F190` (the vehicle VIN
      echoed by the module confirms the capture is from this car).
- [ ] 5. Trace capture of one full dump for the record:
      `faraday --adapter <dev> -vvv asbuilt dump --module <m> --output json 2> ./hil/<date>/<m>-dump.log`
- [ ] 6. Write the validation record `./hil/<date>/<m>-record.md` with:
      date, VIN (last 6), adapter, faraday version, software part number,
      snapshot file name, and any anomalies.

**Expected results:** snapshots contain every catalogued block with non-zero
data; `ecu-info` returns part numbers; F190 matches the vehicle VIN.

**Pass criteria:** all files present and consistent for each module.

**Record (per module):**

| Field | BCM | IPC | PCM |
|---|---|---|---|
| Blocks captured | | | |
| Software part number | | | |
| F190 matches VIN? | | | |
| Anomalies | | | |

---

### M8-C4 — FORScan Cross-Validation of Feature Values

**Purpose:** prove the faraday decoder reads the same feature values FORScan
reports for the same physical state.

**Steps:**

- [ ] 1. In FORScan, read the same BCM/IPC/PCM as-built blocks (FORScan lists
      module addresses 726/720/7E0) and note 3–5 feature values per module.
- [ ] 2. In faraday, `faraday asbuilt list --module <m>` and compare value by
      value (DRL, unlock beeps, TPMS units, speed units, auto-lock, …).
- [ ] 3. Deliberately change one safe feature with FORScan, then read it with
      `faraday asbuilt show --module <m> --feature <f>` — faraday must show
      FORScan's new value.
- [ ] 4. Restore the value with faraday (`asbuilt write … --commit`), confirm
      FORScan agrees.

**Expected results:** faraday and FORScan agree on every compared feature,
in both directions.

**Pass criteria:** zero unexplained disagreements; every disagreement is
recorded as a decoder bug with the block/bytes involved.

**Record:**

| Field | Value |
|---|---|
| Features compared (per module) | |
| Agreements / disagreements | |
| Decoder bugs found (block, field, detail) | |

---

### M8-C5 — Checksum Algorithm Confirmation

**Purpose:** faraday currently ships `Checksum::Sum8` unused; this determines
whether BCM blocks carry a checksum and where.

**Steps:**

- [ ] 1. Dump the target block: `faraday read-did --module bcm 0701 --output raw`
      (save the hex).
- [ ] 2. Change one feature with FORScan (e.g. unlock_beeps) and dump again.
- [ ] 3. Byte-diff the two dumps. If exactly one byte beyond the changed
      feature bits also changed, that byte is the checksum candidate.
- [ ] 4. Repeat steps 1–3 twice more with different features.
- [ ] 5. Test the candidate: verify `Sum8` (low 8 bits of the sum of all other
      bytes) reproduces the observed value; if not, record the three
      (before, after) pairs for offline analysis.

**Expected results:** either Sum8 is confirmed at a known byte position, or
three (before, after) pairs are captured for analysis.

**Pass criteria:** two consecutive dumps confirm the same rule, or pairs are
recorded.

**Record:**

| Field | Value |
|---|---|
| Checksum byte position | |
| Algorithm (Sum8 confirmed?) | |
| Before/after pairs captured | |

---

### M8-C6 — Discovery Capture for the 7 Missing Modules

**Purpose:** seed future APIM/HVAC/DSM/ABS/RCM/PAM/PSCM catalogs.

**Steps (repeat per module — `apim`, `hvac`, `dsm`, `abs`, `rcm`, `pam`, `pscm`):**

- [ ] 1. `faraday read-did --module <m> F101 --output raw` — heartbeat probe
      (module awake?).
- [ ] 2. `faraday read-did --module <m> F190 --output raw` — VIN echo.
- [ ] 3. `faraday read-did --module <m> F194 --output raw` — software part
      number.
- [ ] 4. `faraday ecu-info --module <m>` — full identification.
- [ ] 5. Probe the block DIDs documented in `../reference/DIDs.md` for the module;
      save every raw read into `./hil/<date>/<m>-discovery.txt`.
- [ ] 6. Note which DIDs answered and which returned NRC `0x11`.

**Expected results:** an identification line per module; a discovery file
listing responsive DIDs.

**Pass criteria:** files present for all attempted modules.

**Record (per module):**

| Field | APIM | HVAC | DSM | ABS | RCM | PAM | PSCM |
|---|---|---|---|---|---|---|---|
| Heartbeat OK? | | | | | | | |
| Software part number | | | | | | | |
| Responsive DIDs (count) | | | | | | | |

---

## M9 — Full HIL Regression

### M9-R1 — End-to-End Regression Session

**Purpose:** one continuous session re-running the complete set after every
fix that came out of earlier sessions (real algorithm, corrected catalogs).

**Steps:**

- [ ] 1. Fresh session setup; confirm the seed/key known-answer test passes
      (`cargo test -p faraday-core seed_key` — green only after M4-S1 is
      implemented).
- [ ] 2. Re-run in order: M7-A1 steps 1–7 → M4-H1 (write + physical check +
      restore) → M4-H3 → M4-H8 → M8-C1..C3 spot checks (one module).
- [ ] 3. `cargo test --all-features` on the laptop against nothing (suite is
      emulator-based) — must stay green.
- [ ] 4. Record the full-session pass/fail matrix in the Status Board above.

**Expected results:** every re-run matches its original expected results.

**Pass criteria:** zero regressions vs. the earlier sessions.

**Record:**

| Field | Value |
|---|---|
| Session date | |
| Items re-run | |
| Regressions found | |
| Overall result | |
