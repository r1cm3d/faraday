//! Shared harness for CLI integration tests: spawns a fresh `faraday-emu`
//! PTY per test and invokes the real `faraday` binary against it.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

pub struct Emulator {
    pub child: Child,
    pub adapter: PathBuf,
    pub dir: PathBuf,
}

impl Emulator {
    pub fn spawn(fault: &str) -> Self {
        Self::spawn_with(&["--fault", fault])
    }

    pub fn spawn_with(extra: &[&str]) -> Self {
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

    pub fn run(&self, args: &[&str]) -> Output {
        run(&self.adapter, &self.dir, args)
    }

    pub fn run_live(&self, args: &[&str], duration: Duration) -> String {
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

pub fn emulator_binary() -> PathBuf {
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

pub fn unique_dir() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("faraday-it-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create test dir");
    dir
}

pub fn cli_command(adapter: &Path, data_home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_faraday"));
    command
        .arg("--adapter")
        .arg(adapter)
        .env("XDG_DATA_HOME", data_home)
        .env("HOME", data_home)
        .env_remove("FARADAY_ADAPTER");
    command
}

pub fn run(adapter: &Path, data_home: &Path, args: &[&str]) -> Output {
    cli_command(adapter, data_home)
        .args(args)
        .output()
        .expect("run faraday")
}

pub fn text(output: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

pub fn assert_success(output: &Output, what: &str) {
    assert!(
        output.status.success(),
        "{what} failed with {}:\n{}",
        output.status,
        text(output)
    );
}
