//! Entry point: CLI argument parsing, terminal setup, and main event loop.

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use faraday_tui::{
    app::{self, ActiveTab},
    ui,
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use std::{
    io,
    time::{Duration, Instant},
};
use tracing::{error, info};

#[derive(Parser)]
#[command(
    name = "faraday-tui",
    version,
    about = "Comprehensive Ford diagnostic terminal UI"
)]
struct Args {
    #[arg(
        long,
        env = "FARADAY_ADAPTER",
        default_value = "/dev/ttyUSB0",
        help = "OBD-II adapter device path or port"
    )]
    adapter: String,

    #[arg(
        short,
        long,
        help = "Increase verbosity (-v, -vv, -vvv)",
        action = clap::ArgAction::Count
    )]
    verbose: u8,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    setup_logging(args.verbose)?;
    info!("Faraday TUI v{} starting", env!("CARGO_PKG_VERSION"));
    run_tui(args).await
}

async fn run_tui(args: Args) -> Result<()> {
    let app = app::App::new(args.adapter).await?;

    std::panic::set_hook(Box::new(|info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        eprintln!("panic: {info}");
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, app).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    let _ = std::panic::take_hook();

    if let Err(err) = res {
        error!("TUI error: {}", err);
    }

    Ok(())
}

const TICK_RATE_MS: u64 = 100;

async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    mut app: app::App<
        faraday_core::transport::isotp::IsoTp<faraday_core::link::vlinker::VLinkerFs>,
    >,
) -> Result<()> {
    let mut last_tick = Instant::now();
    let tick_rate = Duration::from_millis(TICK_RATE_MS);

    loop {
        terminal.draw(|f| ui::draw(f, &mut app))?;

        let timeout = tick_rate.saturating_sub(last_tick.elapsed());

        if crossterm::event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('r') => app.reset_data(),
                    KeyCode::Char('p') => app.toggle_pause(),
                    KeyCode::Char('?') => app.toggle_help(),
                    KeyCode::Char('e') => {
                        let toast = export_panels(&app);
                        app.toast = Some(toast);
                    }
                    KeyCode::Left => app.prev_tab(),
                    KeyCode::Right => app.next_tab(),
                    KeyCode::Char('1') => app.goto_tab(ActiveTab::Engine),
                    KeyCode::Char('2') => app.goto_tab(ActiveTab::Transmission),
                    KeyCode::Char('3') => app.goto_tab(ActiveTab::Body),
                    KeyCode::Char('4') => app.goto_tab(ActiveTab::Safety),
                    KeyCode::Char('5') => app.goto_tab(ActiveTab::Adas),
                    KeyCode::Char('6') => app.goto_tab(ActiveTab::Climate),
                    KeyCode::Char('7') => app.goto_tab(ActiveTab::Infotainment),
                    KeyCode::Char('8') => app.goto_tab(ActiveTab::Analytics),
                    KeyCode::Char('9') => app.goto_tab(ActiveTab::Health),
                    KeyCode::Char('0') => app.goto_tab(ActiveTab::Glossary),
                    KeyCode::Up | KeyCode::Char('k') if app.active_tab == ActiveTab::Glossary => {
                        app.scroll_glossary_up()
                    }
                    KeyCode::Down | KeyCode::Char('j') if app.active_tab == ActiveTab::Glossary => {
                        app.scroll_glossary_down()
                    }
                    _ => {}
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.on_tick().await?;
            last_tick = Instant::now();
        }
    }
}

/// Writes every panel's current state as JSONL and returns a status toast message.
fn export_panels<T: faraday_core::transport::IsoTpTransport>(app: &app::App<T>) -> String {
    let lines = app.export_jsonl_lines();
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let dir = export_dir();
    let path = dir.join(format!("tui-export-{stamp}.jsonl"));

    match std::fs::create_dir_all(&dir).and_then(|_| {
        use std::io::Write;
        let mut file = std::fs::File::create(&path)?;
        for line in &lines {
            writeln!(file, "{}", line)?;
        }
        Ok(())
    }) {
        Ok(()) => format!("Exported {} records to {}", lines.len(), path.display()),
        Err(e) => format!("Export failed: {}", e),
    }
}

fn export_dir() -> std::path::PathBuf {
    std::env::var("XDG_DATA_HOME")
        .ok()
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| std::path::PathBuf::from(h).join(".local").join("share"))
        })
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("faraday")
        .join("exports")
}

fn setup_logging(verbose: u8) -> Result<()> {
    let level = match verbose {
        0 => tracing::Level::ERROR,
        1 => tracing::Level::WARN,
        2 => tracing::Level::INFO,
        _ => tracing::Level::DEBUG,
    };

    let subscriber = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_target(false)
        .finish();

    tracing::subscriber::set_global_default(subscriber)?;
    Ok(())
}
