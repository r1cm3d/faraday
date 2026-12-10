//! Unit tests for app polling, backoff, export, and analytics persistence.

use super::*;

use async_trait::async_trait;
use faraday_core::{CanBus, CanId, Error, Result as CoreResult};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct MockConfig {
    fail_reads: bool,
}

#[derive(Default)]
struct MockTransport {
    config: Arc<Mutex<MockConfig>>,
    reads: Arc<Mutex<usize>>,
    last_request: Arc<Mutex<Vec<u8>>>,
}

impl MockTransport {
    fn failing() -> Self {
        Self {
            config: Arc::new(Mutex::new(MockConfig { fail_reads: true })),
            reads: Arc::new(Mutex::new(0)),
            last_request: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn working() -> Self {
        Self::default()
    }
}

fn pid_data_len(pid: u8) -> usize {
    match pid {
        0x0C | 0x10 | 0x14 | 0x15 | 0x42 | 0x5E => 2,
        _ => 1,
    }
}

fn mock_response(request: &[u8]) -> Vec<u8> {
    match request.first().copied() {
        Some(0x01) => {
            let mut resp = vec![0x41];
            for &pid in &request[1..] {
                resp.push(pid);
                let len = pid_data_len(pid);
                for i in 0..len {
                    resp.push(match pid {
                        0x0C => {
                            if i == 0 {
                                0x1E
                            } else {
                                0x84
                            }
                        }
                        0x42 => {
                            if i == 0 {
                                0x37
                            } else {
                                0x0C
                            }
                        }
                        _ => 0x40,
                    });
                }
            }
            resp
        }
        Some(0x10) => vec![0x50, request[1], 0x00, 0x19, 0x01, 0xF4],
        Some(0x3E) => vec![0x7E, 0x00],
        Some(0x22) => {
            let did = ((request[1] as u16) << 8) | request[2] as u16;
            match did {
                0xDD01 => vec![0x62, 0xDD, 0x01, 0x82],
                0xDD02 => vec![0x62, 0xDD, 0x02, 0x03, 0x04],
                0xDD03 => vec![0x62, 0xDD, 0x03, 0x00, 0x0A],
                0xDD04 => vec![0x62, 0xDD, 0x04, 0x02, 0x08],
                0xDD05 => vec![0x62, 0xDD, 0x05, 0b00_1011],
                0xB003 => vec![0x62, 0xB0, 0x03, 0x64],
                0x4003 => vec![0x62, 0x40, 0x03, 0b1111_1111],
                0xE002 => vec![0x62, 0xE0, 0x02, 0x01],
                0xE003 => vec![0x62, 0xE0, 0x03, 0xD5],
                0xA003 => vec![0x62, 0xA0, 0x03, 0x02],
                0xA010 => {
                    let mut resp = vec![0x62, 0xA0, 0x10];
                    resp.extend_from_slice(b"3.4.19200\0");
                    resp
                }
                0xF101 => vec![0x62, 0xF1, 0x01, 0x01],
                0x4001 => vec![0x62, 0x40, 0x01, 0x36, 0xEE],
                0xF194 => {
                    let mut resp = vec![0x62, 0xF1, 0x94];
                    resp.extend_from_slice(b"HU5T-14G370-AAB");
                    resp
                }
                _ => vec![0x62, request[1], request[2], 0x00],
            }
        }
        _ => vec![0x7F, request.first().copied().unwrap_or(0), 0x11],
    }
}

#[async_trait]
impl IsoTpTransport for MockTransport {
    async fn send(&mut self, _req: CanId, _resp: CanId, data: &[u8]) -> CoreResult<()> {
        *self.last_request.lock().unwrap() = data.to_vec();
        Ok(())
    }

    async fn receive(&mut self, _req: CanId, _resp: CanId) -> CoreResult<Vec<u8>> {
        *self.reads.lock().unwrap() += 1;
        if self.config.lock().unwrap().fail_reads {
            return Err(Error::link("mock adapter offline"));
        }
        let request = self.last_request.lock().unwrap().clone();
        Ok(mock_response(&request))
    }

    async fn request_response(
        &mut self,
        req: CanId,
        resp: CanId,
        data: &[u8],
    ) -> CoreResult<Vec<u8>> {
        self.send(req, resp, data).await?;
        self.receive(req, resp).await
    }

    async fn set_timeout(&mut self, _timeout: Duration) {}

    async fn set_can_bus(&mut self, _bus: CanBus) -> CoreResult<()> {
        Ok(())
    }
}

fn working_app() -> (
    App<MockTransport>,
    Arc<Mutex<MockConfig>>,
    Arc<Mutex<usize>>,
) {
    let transport = MockTransport::working();
    let config = transport.config.clone();
    let reads = transport.reads.clone();
    let mut app = App::with_executor(CommandExecutor::new(transport));
    app.set_analytics_path(std::env::temp_dir().join(format!(
        "faraday-tui-test-{}-analytics.jsonl",
        std::process::id()
    )));
    (app, config, reads)
}

#[tokio::test]
async fn all_tabs_poll_on_their_intervals() {
    let (mut app, _config, reads) = working_app();

    app.on_tick().await.unwrap();
    let after_first = *reads.lock().unwrap();
    assert!(after_first > 0, "first tick must poll the engine panel");
    assert!(app.engine.latest.rpm.is_some(), "engine data populated");

    app.goto_tab(ActiveTab::Transmission);
    app.on_tick().await.unwrap();
    assert!(
        app.transmission.data.fluid_temp.is_some(),
        "transmission data populated"
    );

    app.goto_tab(ActiveTab::Body);
    app.on_tick().await.unwrap();
    assert!(app.body.data.lighting_circuits.is_some());

    app.goto_tab(ActiveTab::Climate);
    app.on_tick().await.unwrap();
    assert!(app.climate.data.blower_speed.is_some());

    app.goto_tab(ActiveTab::Infotainment);
    app.on_tick().await.unwrap();
    assert!(app.infotainment.data.bt_device_count.is_some());
    assert_eq!(
        app.infotainment.data.software_version.as_deref(),
        Some("3.4.19200")
    );

    app.goto_tab(ActiveTab::Adas);
    app.on_tick().await.unwrap();
    assert!(app.adas.data.camera_status.is_some());
    assert!(app.adas.data.detection_confidence.is_some());

    app.goto_tab(ActiveTab::Health);
    app.on_tick().await.unwrap();
    assert!(app.health.modules[0].voltage.is_some());
    assert!(app.health.modules[0].software_version.is_some());
}

#[tokio::test]
async fn engine_data_includes_maf() {
    let (mut app, _config, _reads) = working_app();
    app.on_tick().await.unwrap();
    assert!(
        app.engine.latest.maf_rate.is_some(),
        "MAF PID 0x10 must be requested"
    );
}

#[tokio::test]
async fn transmission_decodes_line_pressure_and_solenoids() {
    let (mut app, _config, _reads) = working_app();
    app.goto_tab(ActiveTab::Transmission);
    app.on_tick().await.unwrap();

    let d = &app.transmission.data;
    assert_eq!(d.line_pressure, Some(520.0));
    assert_eq!(d.solenoids[0], Some(true));
    assert_eq!(d.solenoids[2], Some(false));
    assert_eq!(d.solenoids[3], Some(true));
    assert_eq!(d.solenoids[5], Some(false));
}

#[tokio::test]
async fn errors_surface_without_panicking_and_back_off() {
    let transport = MockTransport::failing();
    let config = transport.config.clone();
    let mut app = App::with_executor(CommandExecutor::new(transport));

    app.goto_tab(ActiveTab::Engine);
    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(260)).await;
        app.on_tick().await.unwrap();
    }

    assert_eq!(app.connection_status, ConnectionStatus::Error);
    assert!(app.error_message.is_some());
    assert!(
        app.consecutive_errors[ActiveTab::Engine.index()] >= BACKOFF_THRESHOLD,
        "consecutive failures must be tracked"
    );

    let errors_before = app.consecutive_errors[ActiveTab::Engine.index()];
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(260)).await;
        app.on_tick().await.unwrap();
    }
    let engine_polls = app.consecutive_errors[ActiveTab::Engine.index()] - errors_before;
    assert!(
        engine_polls <= 2,
        "backing-off panel must poll far less often than once per tick (polled {engine_polls} times in 4 ticks)"
    );

    config.lock().unwrap().fail_reads = false;
    tokio::time::sleep(Duration::from_millis(260)).await;
    app.on_tick().await.unwrap();
    assert_eq!(app.connection_status, ConnectionStatus::Connected);
    assert_eq!(app.consecutive_errors[ActiveTab::Engine.index()], 0);
}

#[tokio::test]
async fn export_lines_are_valid_jsonl() {
    let (mut app, _config, _reads) = working_app();
    app.on_tick().await.unwrap();
    app.goto_tab(ActiveTab::Transmission);
    app.on_tick().await.unwrap();

    let lines = app.export_jsonl_lines();
    assert!(!lines.is_empty());

    for line in &lines {
        let parsed: serde_json::Value = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("export line is not valid JSON ({e}): {line}"));
        assert!(parsed["record"].is_string(), "record type missing: {line}");
        assert!(parsed["timestamp_ms"].is_u64(), "timestamp missing: {line}");
    }

    let records: Vec<serde_json::Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let names: Vec<&str> = records
        .iter()
        .map(|r| r["record"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"engine"));
    assert!(names.contains(&"transmission"));
    assert!(names.contains(&"health"));
}

#[test]
fn analytics_line_is_valid_json() {
    let snapshot = crate::panels::engine::EngineSnapshot::default();
    let line = analytics_line(&snapshot);
    let parsed: serde_json::Value = serde_json::from_str(&line).expect("valid JSON");
    assert_eq!(parsed["record"], "analytics");
    assert!(parsed["timestamp_ms"].is_u64());
}

#[tokio::test]
async fn analytics_persistence_appends_to_file() {
    let path = std::env::temp_dir().join(format!(
        "faraday-tui-test-persist-{}.jsonl",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);

    let transport = MockTransport::working();
    let mut app = App::with_executor(CommandExecutor::new(transport));
    app.set_analytics_path(path.clone());

    app.on_tick().await.unwrap();
    app.on_tick().await.unwrap();

    let content = std::fs::read_to_string(&path).expect("analytics file written");
    let lines: Vec<&str> = content.lines().collect();
    assert!(!lines.is_empty(), "at least one analytics line persisted");
    let parsed: serde_json::Value = serde_json::from_str(lines[0]).expect("valid JSON");
    assert_eq!(parsed["record"], "analytics");

    let _ = std::fs::remove_file(&path);
}

#[test]
fn tab_navigation_wraps() {
    let transport = MockTransport::working();
    let mut app = App::with_executor(CommandExecutor::new(transport));

    assert_eq!(app.active_tab, ActiveTab::Engine);
    app.prev_tab();
    assert_eq!(app.active_tab, ActiveTab::Glossary);
    app.next_tab();
    assert_eq!(app.active_tab, ActiveTab::Engine);

    app.goto_tab(ActiveTab::Glossary);
    app.next_tab();
    assert_eq!(app.active_tab, ActiveTab::Engine);

    for (i, expected) in ActiveTab::all().iter().enumerate() {
        assert_eq!(ActiveTab::from_index(i), *expected);
    }
}

#[test]
fn help_overlay_toggles() {
    let transport = MockTransport::working();
    let mut app = App::with_executor(CommandExecutor::new(transport));
    assert!(!app.show_help);
    app.toggle_help();
    assert!(app.show_help);
    app.toggle_help();
    assert!(!app.show_help);
}

#[tokio::test]
async fn renders_all_panels_into_test_backend() {
    let (mut app, _config, _reads) = working_app();
    app.on_tick().await.unwrap();
    app.goto_tab(ActiveTab::Transmission);
    app.on_tick().await.unwrap();

    for tab in ActiveTab::all() {
        app.goto_tab(tab);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|f| crate::ui::draw(f, &mut app))
            .expect("panel render must not panic");

        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol.as_str())
            .collect();
        assert!(text.contains("Faraday Diagnostics"), "tab bar missing");
        assert!(
            text.contains("upd/s") && text.contains("pts"),
            "status-bar metrics missing"
        );
        assert!(
            text.contains("Keys") && text.contains("e: export"),
            "help bar missing for {:?}",
            tab
        );
    }
}

#[test]
fn help_overlay_renders_keybindings() {
    let (mut app, _config, _reads) = working_app();
    app.toggle_help();

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal
        .draw(|f| crate::ui::draw(f, &mut app))
        .expect("overlay render must not panic");

    let text: String = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol.as_str())
        .collect();
    assert!(text.contains("Key Bindings"), "overlay title missing");
    assert!(text.contains("export all panel data"), "export key missing");
    assert!(text.contains("toggle this help"), "close hint missing");
}

#[tokio::test]
async fn paused_app_does_not_poll() {
    let (mut app, _config, reads) = working_app();
    app.toggle_pause();
    app.on_tick().await.unwrap();
    assert_eq!(reads.lock().unwrap().clone(), 0);
    assert_eq!(app.connection_status, ConnectionStatus::Disconnected);
}
