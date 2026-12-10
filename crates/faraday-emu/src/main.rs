/*!
PTY-based OBD-II ECU emulator for faraday.

Creates a virtual serial port (PTY) that speaks the ELM327/STN text protocol,
allowing faraday to connect as if it were a real OBD-II adapter.
*/

mod pty;

use anyhow::{Context, Result};
use clap::Parser;
use faraday_emu::{config::SimConfig, ecu::FaultMode, handler::EcuHandler};
use pty::PtyPair;
use std::os::unix::io::{AsRawFd, OwnedFd};
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::unix::AsyncFd;
use tokio::signal;
use tracing::info;

#[derive(Parser)]
#[command(name = "faraday-emu", version, about = "PTY-based OBD-II ECU emulator")]
struct Args {
    #[arg(long, help = "Symlink from PATH to PTY slave (e.g. /tmp/faraday-dev)")]
    link: Option<PathBuf>,

    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,

    #[arg(
        long,
        value_enum,
        default_value = "none",
        help = "Inject a transport fault"
    )]
    fault: FaultMode,

    #[arg(
        long,
        value_name = "FILE",
        help = "Load VIN/RPM/voltage from a YAML scenario"
    )]
    scenario: Option<PathBuf>,

    #[arg(long, help = "VIN reported by the emulated PCM (overrides scenario)")]
    vin: Option<String>,

    #[arg(
        long,
        help = "Base idle RPM reported by the emulated PCM (overrides scenario)"
    )]
    rpm: Option<f64>,

    #[arg(long, help = "Base battery voltage in volts (overrides scenario)")]
    voltage: Option<f64>,

    #[arg(
        long,
        help = "Report zero RPM so write preconditions see KOEO (overrides scenario)"
    )]
    engine_off: bool,

    #[arg(
        long,
        value_name = "CODE",
        help = "DTC code (e.g. U0100) returned by mode 03; repeatable"
    )]
    stored_dtc: Vec<String>,

    #[arg(
        long,
        help = "Corrupt the first read-back after each write to exercise rollback"
    )]
    mangle_write_readback: bool,

    #[arg(
        long,
        value_name = "N",
        help = "Refuse one write after the first N successful ones (tests profile rollback)"
    )]
    fail_write_after: Option<usize>,

    #[arg(
        long,
        help = "Answer '?' to all STN commands so auto-detection selects the ELM327 path"
    )]
    elm_only: bool,

    #[arg(
        long,
        value_name = "TEXT",
        help = "Override the adapter identification string (STI/ATI)"
    )]
    identity: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    setup_logging(args.verbose);

    let mut config = match &args.scenario {
        Some(path) => SimConfig::load(path)?,
        None => SimConfig::default(),
    };
    if let Some(vin) = args.vin {
        config.vin = vin;
    }
    if let Some(rpm) = args.rpm {
        config.rpm = rpm;
    }
    if let Some(voltage) = args.voltage {
        config.voltage = voltage;
    }
    if args.engine_off {
        config.rpm = 0.0;
    }
    if !args.stored_dtc.is_empty() {
        config.stored_dtcs = args.stored_dtc;
    }
    if args.mangle_write_readback {
        config.mangle_write_readback = true;
    }
    config.fail_write_after = args.fail_write_after;
    config.validate()?;

    let pair = PtyPair::open(args.link.as_deref()).context("Failed to open PTY")?;
    println!("{}", pair.slave_path.display());
    info!("PTY slave: {}", pair.slave_path.display());

    let _cleanup = pair.cleanup;
    let async_fd = AsyncFd::new(pair.master).context("Failed to register PTY with tokio")?;

    let mut handler = EcuHandler::with_options(args.fault, config, args.elm_only, args.identity);
    let mut sigterm = signal::unix::signal(signal::unix::SignalKind::terminate())
        .context("Failed to install SIGTERM handler")?;

    tokio::select! {
        _ = signal::ctrl_c() => { info!("Ctrl-C received, shutting down"); }
        _ = sigterm.recv()   => { info!("SIGTERM received, shutting down"); }
        r = io_loop(&async_fd, &mut handler) => {
            r.context("IO loop error")?;
        }
    }

    Ok(())
}

async fn io_loop(async_fd: &AsyncFd<OwnedFd>, handler: &mut EcuHandler) -> Result<()> {
    let fd = async_fd.as_raw_fd();
    let mut line_buf: Vec<u8> = Vec::with_capacity(128);
    let tick_interval = Duration::from_millis(200);

    loop {
        let mut guard = match tokio::time::timeout(tick_interval, async_fd.readable()).await {
            Ok(guard) => guard?,
            Err(_) => {
                handler.tick(tick_interval);
                continue;
            }
        };
        let mut buf = [0u8; 256];

        match guard.try_io(|_| nix::unistd::read(fd, &mut buf).map_err(std::io::Error::from)) {
            Ok(Ok(0)) => return Ok(()),
            Ok(Ok(n)) => {
                for &byte in &buf[..n] {
                    if byte == b'\r' {
                        let line = String::from_utf8_lossy(&line_buf).trim().to_uppercase();
                        let cmd = EcuHandler::parse_command(&line);
                        let response = handler.handle(cmd);
                        write_response(fd, &response)?;
                        line_buf.clear();
                    } else if byte != b'\n' {
                        line_buf.push(byte);
                    }
                }
            }
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {}
        }
    }
}

fn write_response(fd: i32, data: &[u8]) -> Result<()> {
    let mut written = 0;
    while written < data.len() {
        let n = unsafe {
            libc::write(
                fd,
                data[written..].as_ptr() as *const libc::c_void,
                data.len() - written,
            )
        };
        if n < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        written += n as usize;
    }
    Ok(())
}

fn setup_logging(verbose: u8) {
    let level = match verbose {
        0 => tracing::Level::WARN,
        1 => tracing::Level::INFO,
        2 => tracing::Level::DEBUG,
        _ => tracing::Level::TRACE,
    };
    let _ = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_target(false)
        .try_init();
}
