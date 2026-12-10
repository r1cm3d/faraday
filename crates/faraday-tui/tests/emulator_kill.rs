//! End-to-end test: killing the emulator mid-session surfaces errors without a panic.
//!
//! Spawns a real `faraday-emu` PTY, connects the TUI app to it, collects data,
//! then kills the emulator and verifies every subsequent poll surfaces an error
//! instead of panicking or pretending the data is fresh.

use faraday_tui::app::{App, ConnectionStatus};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

fn emulator_binary() -> std::path::PathBuf {
    let tui = PathBuf::from(env!("CARGO_BIN_EXE_faraday-tui"));
    let name = format!("faraday-emu{}", std::env::consts::EXE_SUFFIX);
    let binary = tui.with_file_name(name);

    static BUILD: OnceLock<()> = OnceLock::new();
    BUILD.get_or_init(|| {
        let mut command = Command::new(env!("CARGO"));
        command.args(["build", "-p", "faraday-emu", "--bin", "faraday-emu"]);
        if tui.to_string_lossy().contains("/release/") {
            command.arg("--release");
        }
        let status = command.status().expect("run cargo build for faraday-emu");
        assert!(status.success(), "failed to build faraday-emu");
    });

    binary
}

#[tokio::test]
async fn emulator_kill_surfaces_errors_without_panicking() {
    let dir = std::env::temp_dir().join(format!("faraday-tui-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test dir");
    let adapter = dir.join("tty");

    let mut emu: Child = Command::new(emulator_binary())
        .arg("--link")
        .arg(&adapter)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn faraday-emu");

    let deadline = Instant::now() + Duration::from_secs(5);
    while !adapter.exists() {
        assert!(Instant::now() < deadline, "emulator did not create PTY");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Build the same App the TUI binary builds (connect + bus init).
    let mut app = App::new(adapter.to_string_lossy().to_string())
        .await
        .expect("app connects to the emulator");

    // Collect real data before the kill.
    tokio::time::sleep(Duration::from_millis(300)).await;
    app.on_tick().await.unwrap();
    assert!(
        app.engine.latest.rpm.is_some(),
        "engine data must be populated before the emulator is killed"
    );

    // Kill the emulator mid-session.
    let _ = emu.kill();
    let _ = emu.wait();

    for _ in 0..3 {
        tokio::time::sleep(Duration::from_millis(300)).await;
        app.on_tick().await.unwrap();
        assert_eq!(
            app.connection_status,
            ConnectionStatus::Error,
            "dead emulator must surface an error, not stale success"
        );
        assert!(
            app.error_message.is_some(),
            "an actionable error message must be present"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
