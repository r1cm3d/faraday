//! End-to-end CLI tests driven through the PTY ECU emulator.
//!
//! Each test spawns a fresh `faraday-emu` process, then invokes the real
//! `faraday` binary against the emulator's virtual serial port. State is kept
//! per-emulator, so write/restore round trips are observable across commands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

struct Emulator {
    child: Child,
    adapter: PathBuf,
    dir: PathBuf,
}

impl Emulator {
    fn spawn(fault: &str) -> Self {
        Self::spawn_with(&["--fault", fault])
    }

    fn spawn_with(extra: &[&str]) -> Self {
        let dir = unique_dir();
        let adapter = dir.join("tty");
        let binary = emulator_binary();
        assert!(
            binary.exists(),
            "emulator binary not found at {}; run `cargo test --workspace`",
            binary.display()
        );

        let child = Command::new(&binary)
            .arg("--link")
            .arg(&adapter)
            .args(extra)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn faraday-emu");

        let deadline = Instant::now() + Duration::from_secs(5);
        while !adapter.exists() {
            assert!(
                Instant::now() < deadline,
                "emulator did not create PTY at {}",
                adapter.display()
            );
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(100));

        Self {
            child,
            adapter,
            dir,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        run(&self.adapter, &self.dir, args)
    }

    fn run_live(&self, args: &[&str], duration: Duration) -> String {
        let mut child = cli_command(&self.adapter, &self.dir)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn faraday live");
        thread::sleep(duration);
        let _ = child.kill();
        text(&child.wait_with_output().expect("collect live output"))
    }
}

impl Drop for Emulator {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn emulator_binary() -> PathBuf {
    let cli = PathBuf::from(env!("CARGO_BIN_EXE_faraday"));
    let name = format!("faraday-emu{}", std::env::consts::EXE_SUFFIX);
    let binary = cli.with_file_name(name);

    static BUILD: OnceLock<()> = OnceLock::new();
    BUILD.get_or_init(|| {
        let mut command = Command::new(env!("CARGO"));
        command.args(["build", "-p", "faraday-emu", "--bin", "faraday-emu"]);
        if cli.to_string_lossy().contains("/release/") {
            command.arg("--release");
        }
        let status = command.status().expect("run cargo build for faraday-emu");
        assert!(status.success(), "failed to build faraday-emu");
    });

    binary
}

fn unique_dir() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("faraday-it-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create test dir");
    dir
}

fn cli_command(adapter: &Path, data_home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_faraday"));
    command
        .arg("--adapter")
        .arg(adapter)
        .env("XDG_DATA_HOME", data_home)
        .env("HOME", data_home)
        .env_remove("FARADAY_ADAPTER");
    command
}

fn run(adapter: &Path, data_home: &Path, args: &[&str]) -> Output {
    cli_command(adapter, data_home)
        .args(args)
        .output()
        .expect("run faraday")
}

fn text(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_success(output: &Output, what: &str) {
    assert!(
        output.status.success(),
        "{what} failed with {}:\n{}",
        output.status,
        text(output)
    );
}

#[test]
fn vin_is_read_from_emulator() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["vin"]);
    assert_success(&out, "vin");
    assert!(
        text(&out).contains("1FA6P8TH5H5123456"),
        "unexpected vin output:\n{}",
        text(&out)
    );
}

#[test]
fn scenario_file_configures_vin() {
    let scenario_dir = unique_dir();
    let scenario = scenario_dir.join("scenario.yaml");
    fs::write(
        &scenario,
        "vin: \"3FA6P0H7XHR123456\"\nrpm: 2500\nvoltage: 12.6\n",
    )
    .expect("write scenario");

    let emu = Emulator::spawn_with(&["--scenario", scenario.to_str().unwrap()]);
    let out = emu.run(&["vin"]);
    assert_success(&out, "vin with scenario");
    assert!(
        text(&out).contains("3FA6P0H7XHR123456"),
        "scenario vin not used:\n{}",
        text(&out)
    );

    let _ = fs::remove_dir_all(&scenario_dir);
}

#[test]
fn cli_flag_overrides_vin() {
    let emu = Emulator::spawn_with(&["--vin", "3FA6P0H7XHR123456"]);
    let out = emu.run(&["vin"]);
    assert_success(&out, "vin with --vin");
    assert!(
        text(&out).contains("3FA6P0H7XHR123456"),
        "--vin override not used:\n{}",
        text(&out)
    );
}

#[test]
fn read_dtc_reports_no_codes() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["read-dtc"]);
    assert_success(&out, "read-dtc");
    assert!(text(&out).contains("No diagnostic trouble codes found"));
}

#[test]
fn clear_dtc_succeeds() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["clear-dtc"]);
    assert_success(&out, "clear-dtc");
    assert!(text(&out).contains("DTCs cleared successfully"));
}

#[test]
fn live_streams_pid_data() {
    let emu = Emulator::spawn("none");
    let out = emu.run_live(&["live", "0C"], Duration::from_millis(1800));
    assert!(
        out.contains("PID 0C"),
        "live output did not contain PID 0C:\n{out}"
    );
}

#[test]
fn read_did_returns_block_data() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["read-did", "--module", "bcm", "0701"]);
    assert_success(&out, "read-did");
    let body = text(&out);
    assert!(body.contains("DID 0701:"), "unexpected output:\n{body}");
    assert!(
        body.contains("0000000403000000"),
        "unexpected DID data:\n{body}"
    );
}

#[test]
fn session_switches_to_extended() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["session", "--module", "bcm", "extended"]);
    assert_success(&out, "session");
    assert!(text(&out).contains("Extended"));
}

#[test]
fn asbuilt_dump_lists_bcm_blocks() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&out, "asbuilt dump");
    let body = text(&out);
    assert!(body.contains("blocks:"));
    assert!(body.contains("726-01"));
}

#[test]
fn asbuilt_show_decodes_feature() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&[
        "asbuilt",
        "show",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
    ]);
    assert_success(&out, "asbuilt show");
    let body = text(&out);
    assert!(body.contains("drl_enabled:"), "unexpected output:\n{body}");
    assert!(body.contains("DRL Enabled"), "unexpected output:\n{body}");
}

#[test]
fn asbuilt_show_decodes_multibit_feature() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&[
        "asbuilt",
        "show",
        "--module",
        "bcm",
        "--feature",
        "welcome_lighting",
    ]);
    assert_success(&out, "asbuilt show welcome_lighting");
    let body = text(&out);
    assert!(
        body.contains("3 seconds") && body.contains("raw: 3"),
        "multi-bit field decoded incorrectly:\n{body}"
    );
}

#[test]
fn asbuilt_show_decodes_tpms_units() {
    let emu = Emulator::spawn("none");
    let out = emu.run(&[
        "asbuilt",
        "show",
        "--module",
        "ipc",
        "--feature",
        "tpms_display_units",
    ]);
    assert_success(&out, "asbuilt show tpms_display_units");
    let body = text(&out);
    assert!(
        body.contains("kpa") && body.contains("raw: 8"),
        "tpms units decoded incorrectly:\n{body}"
    );
}

#[test]
fn write_multibit_feature_round_trips() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);

    let write = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "unlock_beeps",
        "--value",
        "2",
        "--commit",
        "--yes",
    ]);
    assert_success(&write, "asbuilt write unlock_beeps");

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&dump, "asbuilt dump after multi-bit write");
    assert!(
        text(&dump).contains("0008020000020000"),
        "block bytes not updated:\n{}",
        text(&dump)
    );

    let show = emu.run(&[
        "asbuilt",
        "show",
        "--module",
        "bcm",
        "--feature",
        "unlock_beeps",
    ]);
    assert_success(&show, "asbuilt show unlock_beeps");
    let body = text(&show);
    assert!(
        body.contains("Double Beep") && body.contains("raw: 2"),
        "multi-bit write did not round-trip:\n{body}"
    );
}

#[test]
fn write_and_restore_round_trip() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);
    let snapshot = emu.dir.join("bcm-snapshot.json");

    let before = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&before, "asbuilt dump before");
    assert!(text(&before).contains("0000000403000000"));

    let snap = emu.run(&[
        "asbuilt",
        "snapshot",
        "--module",
        "bcm",
        "--output",
        snapshot.to_str().unwrap(),
    ]);
    assert_success(&snap, "asbuilt snapshot");
    assert!(snapshot.exists(), "snapshot file was not written");

    let write = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert_success(&write, "asbuilt write");

    let after_write = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&after_write, "asbuilt dump after write");
    let body = text(&after_write);
    assert!(
        body.contains("0000000003000000"),
        "write not applied:\n{body}"
    );
    assert!(
        body.contains("DRL Disabled"),
        "feature not changed:\n{body}"
    );

    let restore = emu.run(&[
        "asbuilt",
        "restore",
        snapshot.to_str().unwrap(),
        "--commit",
        "--yes",
    ]);
    assert_success(&restore, "asbuilt restore");

    let after_restore = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&after_restore, "asbuilt dump after restore");
    let body = text(&after_restore);
    assert!(
        body.contains("0000000403000000"),
        "restore did not revert state:\n{body}"
    );
    assert!(
        body.contains("DRL Enabled"),
        "feature was not restored:\n{body}"
    );
}

#[test]
fn profile_validate_accepts_known_feature() {
    let dir = unique_dir();
    let profile = dir.join("profile.yaml");
    fs::write(&profile, "modules:\n  bcm:\n    drl_enabled: false\n").expect("write profile");

    let out = run(
        &dir,
        &dir,
        &["profile", "validate", profile.to_str().unwrap()],
    );
    assert_success(&out, "profile validate");
    assert!(text(&out).contains("Profile valid"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn profile_apply_writes_feature() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);
    let profile = emu.dir.join("profile.yaml");
    fs::write(&profile, "modules:\n  bcm:\n    drl_enabled: false\n").expect("write profile");

    let out = emu.run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--commit",
        "--yes",
    ]);
    assert_success(&out, "profile apply");
    assert!(text(&out).contains("Summary: 1 written, 0 failed"));

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&dump, "asbuilt dump after profile apply");
    assert!(text(&dump).contains("0000000003000000"));
}

#[test]
fn timeout_fault_surfaces_as_error() {
    let emu = Emulator::spawn("timeout");
    let out = emu.run(&["vin"]);
    assert!(
        !out.status.success(),
        "timeout fault reported success:\n{}",
        text(&out)
    );
}

#[test]
fn negative_fault_surfaces_as_error() {
    let emu = Emulator::spawn("negative");
    let out = emu.run(&["session", "--module", "bcm", "extended"]);
    assert!(
        !out.status.success(),
        "negative fault reported success:\n{}",
        text(&out)
    );
}

#[test]
fn pending_fault_surfaces_as_error() {
    let emu = Emulator::spawn("pending");
    let out = emu.run(&["session", "--module", "bcm", "extended"]);
    assert!(
        !out.status.success(),
        "pending fault reported success:\n{}",
        text(&out)
    );
}

#[test]
fn bus_error_fault_surfaces_as_error() {
    let emu = Emulator::spawn("bus-error");
    let out = emu.run(&["vin"]);
    assert!(
        !out.status.success(),
        "bus error fault reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).to_uppercase().contains("BUS ERROR"),
        "bus error was not reported:\n{}",
        text(&out)
    );
}

#[test]
fn write_defaults_to_dry_run() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);

    let write = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--yes",
    ]);
    assert_success(&write, "dry-run write");
    assert!(
        text(&write).contains("DRY RUN"),
        "dry run was not announced:\n{}",
        text(&write)
    );

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&dump, "asbuilt dump after dry run");
    assert!(
        text(&dump).contains("0000000403000000"),
        "dry run changed vehicle state:\n{}",
        text(&dump)
    );
}

#[test]
fn write_refused_when_engine_is_running() {
    let emu = Emulator::spawn("none");

    let out = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert!(
        !out.status.success(),
        "write with the engine running reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).contains("engine is running"),
        "refusal did not explain the running engine:\n{}",
        text(&out)
    );
}

#[test]
fn write_refused_on_low_battery_voltage() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off", "--voltage", "11.5"]);

    let out = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert!(
        !out.status.success(),
        "write on a low battery reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).contains("below the 12.4 V minimum"),
        "refusal did not explain the low voltage:\n{}",
        text(&out)
    );
}

#[test]
fn write_refused_with_communication_dtc() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off", "--stored-dtc", "U0100"]);

    let out = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert!(
        !out.status.success(),
        "write with an active communication DTC reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).contains("U0100"),
        "refusal did not name the communication DTC:\n{}",
        text(&out)
    );
}

#[test]
fn write_rolls_back_when_read_back_differs() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off", "--mangle-write-readback"]);

    let write = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert!(
        !write.status.success(),
        "mangled read-back was accepted as a successful write:\n{}",
        text(&write)
    );
    let body = text(&write);
    assert!(
        body.contains("rolled back"),
        "failure did not report the rollback:\n{body}"
    );

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&dump, "asbuilt dump after rollback");
    let body = text(&dump);
    assert!(
        body.contains("0000000403000000"),
        "rollback did not restore the original block:\n{body}"
    );
    assert!(
        body.contains("DRL Enabled"),
        "rollback did not restore the original feature value:\n{body}"
    );
}

#[test]
fn restore_rejects_blocks_outside_the_catalog() {
    let dir = unique_dir();
    let snapshot = dir.join("bad-snapshot.json");
    fs::write(
        &snapshot,
        r#"{"timestamp":"2026-12-10T00:00:00Z","blocks":[{"id":{"module":"726","id":"99"},"description":"bogus","did":29249,"data":[0,0,0,0,0,0,0,0],"expected_len":8,"checksum":"None","features":[]}]}"#,
    )
    .expect("write snapshot");

    let out = run(
        &dir,
        &dir,
        &["asbuilt", "restore", snapshot.to_str().unwrap()],
    );
    assert!(
        !out.status.success(),
        "restore of an unknown DID reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).contains("not in the"),
        "refusal did not mention the catalog whitelist:\n{}",
        text(&out)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn restore_rejects_wrong_block_length() {
    let dir = unique_dir();
    let snapshot = dir.join("short-snapshot.json");
    fs::write(
        &snapshot,
        r#"{"timestamp":"2026-12-10T00:00:00Z","blocks":[{"id":{"module":"726","id":"01"},"description":"BCM block 01","did":1793,"data":[0,0],"expected_len":8,"checksum":"None","features":[]}]}"#,
    )
    .expect("write snapshot");

    let out = run(
        &dir,
        &dir,
        &["asbuilt", "restore", snapshot.to_str().unwrap()],
    );
    assert!(
        !out.status.success(),
        "restore of a short block reported success:\n{}",
        text(&out)
    );
    assert!(
        text(&out).contains("catalog expects"),
        "refusal did not mention the expected length:\n{}",
        text(&out)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ecu_info_reports_identification() {
    let emu = Emulator::spawn("none");

    let out = emu.run(&["ecu-info", "--module", "pcm"]);
    assert_success(&out, "ecu-info");
    let body = text(&out);
    assert!(
        body.contains("HU5T-14G370-AAB"),
        "software part number missing:\n{body}"
    );
    assert!(body.contains("FORD"), "supplier missing:\n{body}");

    let json = emu.run(&["ecu-info", "--module", "pcm", "--output", "json"]);
    assert_success(&json, "ecu-info --output json");
    let parsed: serde_json::Value = serde_json::from_str(&text(&json)).expect("valid JSON");
    assert_eq!(parsed["module"], "Pcm");
    assert_eq!(parsed["supplier_id"], "FORD");
    assert_eq!(parsed["software_number"], "HU5T-14G370-AAB");
}

#[test]
fn read_did_supports_json_and_raw_formats() {
    let emu = Emulator::spawn("none");

    let raw = emu.run(&["read-did", "--module", "hvac", "F101", "--output", "raw"]);
    assert_success(&raw, "read-did --output raw (hvac)");
    assert_eq!(
        text(&raw).trim(),
        "01",
        "HVAC DID F101 must read 01 via the new ModuleArg variant"
    );

    let json = emu.run(&["read-did", "--module", "hvac", "F101", "--output", "json"]);
    assert_success(&json, "read-did --output json");
    let parsed: serde_json::Value = serde_json::from_str(&text(&json)).expect("valid JSON");
    assert_eq!(parsed["module"], "Hvac");
    assert_eq!(parsed["did"], "F101");
    assert_eq!(parsed["data"], "01");
}

#[test]
fn asbuilt_dump_supports_json_and_raw_formats() {
    let emu = Emulator::spawn("none");

    let json = emu.run(&["asbuilt", "dump", "--module", "bcm", "--output", "json"]);
    assert_success(&json, "asbuilt dump --output json");
    let parsed: serde_json::Value = serde_json::from_str(&text(&json)).expect("valid JSON");
    let blocks = parsed["blocks"].as_array().expect("blocks array");
    assert!(
        blocks.iter().any(|b| b["did"] == "0x0701"),
        "BCM 0701 missing from JSON dump"
    );

    let raw = emu.run(&["asbuilt", "dump", "--module", "bcm", "--output", "raw"]);
    assert_success(&raw, "asbuilt dump --output raw");
    let body = text(&raw);
    assert!(
        body.contains("0701:0000000403000000"),
        "raw dump line missing:\n{body}"
    );
}

#[test]
fn asbuilt_list_shows_feature_values() {
    let emu = Emulator::spawn("none");

    let out = emu.run(&["asbuilt", "list", "--module", "bcm"]);
    assert_success(&out, "asbuilt list");
    let body = text(&out);
    assert!(
        body.contains("drl_enabled") && body.contains("Enabled"),
        "feature list missing drl_enabled:\n{body}"
    );
    assert!(
        body.contains("unlock_beeps") && body.contains("Single Beep"),
        "feature list missing unlock_beeps:\n{body}"
    );

    let raw = emu.run(&["asbuilt", "list", "--module", "bcm", "--output", "raw"]);
    assert_success(&raw, "asbuilt list --output raw");
    let body = text(&raw);
    assert!(
        body.contains("drl_enabled=00000001"),
        "raw feature list line missing:\n{body}"
    );
}

#[test]
fn asbuilt_diff_compares_vehicle_against_snapshot() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);
    let snapshot = emu.dir.join("bcm-snapshot.json");

    let snap = emu.run(&[
        "asbuilt",
        "snapshot",
        "--module",
        "bcm",
        "--output",
        snapshot.to_str().unwrap(),
    ]);
    assert_success(&snap, "asbuilt snapshot");

    let write = emu.run(&[
        "asbuilt",
        "write",
        "--module",
        "bcm",
        "--feature",
        "drl_enabled",
        "--value",
        "false",
        "--commit",
        "--yes",
    ]);
    assert_success(&write, "asbuilt write");

    let diff = emu.run(&[
        "asbuilt",
        "diff",
        "--module",
        "bcm",
        "--snapshot",
        snapshot.to_str().unwrap(),
    ]);
    assert_success(&diff, "asbuilt diff");
    let body = text(&diff);
    assert!(
        body.contains("drl_enabled: DRL Enabled -> DRL Disabled"),
        "diff did not report the feature change:\n{body}"
    );

    let json = emu.run(&[
        "asbuilt",
        "diff",
        "--module",
        "bcm",
        "--snapshot",
        snapshot.to_str().unwrap(),
        "--output",
        "json",
    ]);
    assert_success(&json, "asbuilt diff --output json");
    let parsed: serde_json::Value = serde_json::from_str(&text(&json)).expect("valid JSON");
    let changed = parsed["blocks"]
        .as_array()
        .expect("blocks array")
        .iter()
        .find(|b| b["did"] == 1793)
        .expect("0701 block");
    assert_eq!(changed["changed"], true);
    assert_eq!(changed["vehicle_hex"], "0000000003000000");
}

#[test]
fn profile_apply_refuses_vin_mismatch() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);
    let profile = emu.dir.join("profile.yaml");
    fs::write(
        &profile,
        "vehicle:\n  vin: \"1M8GDM9AXKP042788\"\nmodules:\n  bcm:\n    drl_enabled: false\n",
    )
    .expect("write profile");

    let out = emu.run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--commit",
        "--yes",
    ]);
    assert!(
        !out.status.success(),
        "profile with mismatched VIN reported success:\n{}",
        text(&out)
    );
    let body = text(&out);
    assert!(
        body.contains("does not match vehicle VIN"),
        "refusal did not explain the VIN mismatch:\n{body}"
    );

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert!(
        text(&dump).contains("0000000403000000"),
        "refused profile must not change state"
    );
}

#[test]
fn profile_apply_accepts_matching_vin() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off"]);
    let profile = emu.dir.join("profile.yaml");
    fs::write(
        &profile,
        "vehicle:\n  vin: \"1FA6P8TH5H5123456\"\nmodules:\n  bcm:\n    drl_enabled: false\n",
    )
    .expect("write profile");

    let out = emu.run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--commit",
        "--yes",
    ]);
    assert_success(&out, "profile apply with matching VIN");
    assert!(
        text(&out).contains("VIN guard: vehicle VIN matches profile"),
        "VIN guard did not report the match:\n{}",
        text(&out)
    );
}

#[test]
fn profile_apply_is_atomic_under_write_failure() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--engine-off", "--fail-write-after", "1"]);
    let profile = emu.dir.join("profile.yaml");
    fs::write(
        &profile,
        "modules:\n  bcm:\n    drl_enabled: false\n    unlock_beeps: 2\n",
    )
    .expect("write profile");

    let out = emu.run(&[
        "profile",
        "apply",
        profile.to_str().unwrap(),
        "--commit",
        "--yes",
    ]);
    assert!(
        !out.status.success(),
        "profile apply with a failing write reported success:\n{}",
        text(&out)
    );
    let body = text(&out);
    assert!(
        body.contains("rolled back"),
        "failure did not report the rollback:\n{body}"
    );

    let dump = emu.run(&["asbuilt", "dump", "--module", "bcm"]);
    assert_success(&dump, "asbuilt dump after rollback");
    let body = text(&dump);
    assert!(
        body.contains("0000000403000000"),
        "first feature was not rolled back:\n{body}"
    );
    assert!(
        body.contains("0008010000020000"),
        "second block changed state after failed apply:\n{body}"
    );
}
