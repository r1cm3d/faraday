//! Adapter detection and ELM327/STN path integration tests.
//!
//! The emulator can present itself as a full STN adapter (default) or, with
//! `--elm-only`, refuse every STN command so auto-detection must fall back to
//! the generic ELM327 path. `--identity` overrides the identification string
//! to exercise the unsupported-adapter error.

mod common;

use common::{assert_success, text, Emulator};

#[test]
fn vin_is_identical_over_stn_and_elm327_paths() {
    let stn = Emulator::spawn("none");
    let stn_out = stn.run(&["vin"]);
    assert_success(&stn_out, "vin over STN");
    let stn_vin = extract_vin(&text(&stn_out));

    let elm = Emulator::spawn_with(&["--fault", "none", "--elm-only"]);
    let elm_out = elm.run(&["vin"]);
    assert_success(&elm_out, "vin over ELM327");
    let elm_vin = extract_vin(&text(&elm_out));

    assert_eq!(
        stn_vin, elm_vin,
        "the same command must return the same VIN over both adapter paths"
    );
    assert_eq!(stn_vin, "1FA6P8TH5H5123456");
}

#[test]
fn elm327_path_reads_hs_can_dids() {
    let elm = Emulator::spawn_with(&["--fault", "none", "--elm-only"]);

    let out = elm.run(&["read-did", "--module", "pcm", "F190", "--output", "raw"]);
    assert_success(&out, "read-did over ELM327");
    assert_eq!(
        text(&out).trim(),
        "3146413650385448354835313233343536",
        "raw DID data must be the hex-encoded VIN"
    );
}

#[test]
fn elm327_path_refuses_ms_can_with_actionable_error() {
    let elm = Emulator::spawn_with(&["--fault", "none", "--elm-only"]);

    // The BCM sits on MS-CAN, which a generic ELM327 cannot reach.
    let out = elm.run(&["read-did", "--module", "bcm", "0701"]);
    assert!(
        !out.status.success(),
        "MS-CAN read over ELM327 reported success:\n{}",
        text(&out)
    );
    let body = text(&out);
    assert!(
        body.contains("MS-CAN switching requires an STN-based adapter"),
        "refusal did not explain the MS-CAN limitation:\n{body}"
    );
}

#[test]
fn unrecognized_adapter_fails_fast_with_actionable_error() {
    let emu = Emulator::spawn_with(&["--fault", "none", "--identity", "WeirdAdapter 9000"]);

    let out = emu.run(&["vin"]);
    assert!(
        !out.status.success(),
        "unrecognized adapter reported success:\n{}",
        text(&out)
    );
    let body = text(&out);
    assert!(
        body.contains("unrecognized adapter identity"),
        "error did not name the detection failure:\n{body}"
    );
    assert!(
        body.contains("STN") && body.contains("ELM327"),
        "error did not name the supported adapter kinds:\n{body}"
    );
}

fn extract_vin(output: &str) -> String {
    output
        .lines()
        .find(|l| l.contains("VIN:"))
        .map(|l| l.split("VIN:").nth(1).unwrap_or("").trim().to_string())
        .unwrap_or_default()
}
