//! Application state, polling, and tab navigation for the diagnostic TUI.
use anyhow::Result;
use faraday_core::{
    commands::CommandExecutor,
    link::{vlinker::VLinkerFs, LinkLayer},
    transport::isotp::IsoTp,
    transport::IsoTpTransport,
    CanBus,
};
use serde::Serialize;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tracing::warn;

use crate::panels::{
    AdasPanel, AnalyticsPanel, BodyPanel, ClimatePanel, EnginePanel, GlossaryPanel, HealthPanel,
    InfotainmentPanel, SafetyPanel, TransmissionPanel,
};

/// Identifies which diagnostic panel is currently visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveTab {
    /// Engine and powertrain live data (key `1`).
    Engine = 0,
    /// Transmission control module data (key `2`).
    Transmission = 1,
    /// Body control module data (key `3`).
    Body = 2,
    /// ABS, ESC, RCM, and TPMS safety data (key `4`).
    Safety = 3,
    /// Parking aid ultrasonic sensor data (key `5`).
    Adas = 4,
    /// HVAC climate control data (key `6`).
    Climate = 5,
    /// APIM/SYNC infotainment data (key `7`).
    Infotainment = 6,
    /// Session analytics and histograms (key `8`).
    Analytics = 7,
    /// Per-module heartbeat connectivity status (key `9`).
    Health = 8,
    /// Scrollable diagnostic term glossary (key `0`).
    Glossary = 9,
}

/// Total number of diagnostic tabs.
pub const N_TABS: usize = 10;

/// Number of consecutive panel failures before polling backs off.
const BACKOFF_THRESHOLD: u32 = 3;
/// Maximum backoff multiplier applied to a repeatedly failing panel's interval.
const BACKOFF_MAX_MULTIPLIER: u32 = 8;
/// Minimum interval between analytics JSONL persistence writes.
const ANALYTICS_PERSIST_INTERVAL: Duration = Duration::from_secs(5);

impl ActiveTab {
    /// Convert a 0-based index to an `ActiveTab`, defaulting to `Glossary` for out-of-range values.
    pub fn from_index(i: usize) -> Self {
        match i {
            0 => ActiveTab::Engine,
            1 => ActiveTab::Transmission,
            2 => ActiveTab::Body,
            3 => ActiveTab::Safety,
            4 => ActiveTab::Adas,
            5 => ActiveTab::Climate,
            6 => ActiveTab::Infotainment,
            7 => ActiveTab::Analytics,
            8 => ActiveTab::Health,
            _ => ActiveTab::Glossary,
        }
    }

    /// Return the 0-based integer index of this tab.
    pub fn index(self) -> usize {
        self as usize
    }

    /// Return the next tab, wrapping from `Glossary` back to `Engine`.
    pub fn next(self) -> Self {
        ActiveTab::from_index((self.index() + 1) % N_TABS)
    }

    /// Return the previous tab, wrapping from `Engine` back to `Glossary`.
    pub fn prev(self) -> Self {
        ActiveTab::from_index((self.index() + N_TABS - 1) % N_TABS)
    }

    /// Return the minimum polling interval for this tab's data source.
    pub fn poll_interval(self) -> Duration {
        match self {
            ActiveTab::Engine => Duration::from_millis(250),
            ActiveTab::Transmission => Duration::from_millis(500),
            ActiveTab::Body | ActiveTab::Safety | ActiveTab::Adas | ActiveTab::Climate => {
                Duration::from_secs(1)
            }
            ActiveTab::Infotainment | ActiveTab::Analytics | ActiveTab::Health => {
                Duration::from_secs(5)
            }
            ActiveTab::Glossary => Duration::from_secs(60),
        }
    }

    /// Return the short display title shown in the tab bar.
    pub fn title(self) -> &'static str {
        match self {
            ActiveTab::Engine => "1:Engine",
            ActiveTab::Transmission => "2:Trans",
            ActiveTab::Body => "3:Body",
            ActiveTab::Safety => "4:Safety",
            ActiveTab::Adas => "5:ADAS",
            ActiveTab::Climate => "6:Climate",
            ActiveTab::Infotainment => "7:Info",
            ActiveTab::Analytics => "8:Analytics",
            ActiveTab::Health => "9:Health",
            ActiveTab::Glossary => "0:Glossary",
        }
    }

    /// Return every tab in display order.
    pub fn all() -> [ActiveTab; N_TABS] {
        [
            ActiveTab::Engine,
            ActiveTab::Transmission,
            ActiveTab::Body,
            ActiveTab::Safety,
            ActiveTab::Adas,
            ActiveTab::Climate,
            ActiveTab::Infotainment,
            ActiveTab::Analytics,
            ActiveTab::Health,
            ActiveTab::Glossary,
        ]
    }
}

/// OBD-II adapter connection state shown in the status bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnectionStatus {
    /// No connection has been attempted yet.
    Disconnected,
    /// A panel update is in progress.
    Connecting,
    /// The last panel update succeeded.
    Connected,
    /// The last panel update returned an error.
    Error,
}

/// One record of the JSONL export written by the `e` key.
#[derive(Serialize)]
struct ExportRecord<'a> {
    record: &'a str,
    timestamp_ms: u128,
    #[serde(flatten)]
    data: serde_json::Value,
}

/// Top-level application state shared between the event loop and the UI renderer.
pub struct App<T: IsoTpTransport> {
    executor: CommandExecutor<T>,
    /// Currently visible diagnostic tab.
    pub active_tab: ActiveTab,
    /// When `true`, panel data is not refreshed on tick.
    pub paused: bool,
    /// When `true`, the `?` help overlay is displayed.
    pub show_help: bool,
    /// Connection state derived from the most recent panel update.
    pub connection_status: ConnectionStatus,
    /// Human-readable error from the most recent failed panel update.
    pub error_message: Option<String>,
    /// Transient status message (e.g. export path) shown in the status bar.
    pub toast: Option<String>,
    last_panel_update: [Option<Instant>; N_TABS],
    consecutive_errors: [u32; N_TABS],
    /// Total successful panel updates this session.
    pub data_points: u64,
    /// Timestamps of successful panel updates inside the last second.
    update_stamps: std::collections::VecDeque<Instant>,
    last_analytics_persist: Option<Instant>,
    analytics_path: Option<std::path::PathBuf>,

    /// Engine and powertrain panel state.
    pub engine: EnginePanel,
    /// Transmission panel state.
    pub transmission: TransmissionPanel,
    /// Body control module panel state.
    pub body: BodyPanel,
    /// Safety (ABS/RCM/TPMS) panel state.
    pub safety: SafetyPanel,
    /// Parking aid sensor panel state.
    pub adas: AdasPanel,
    /// HVAC climate panel state.
    pub climate: ClimatePanel,
    /// Infotainment panel state.
    pub infotainment: InfotainmentPanel,
    /// Session analytics panel state.
    pub analytics: AnalyticsPanel,
    /// Module health panel state.
    pub health: HealthPanel,
    /// Glossary panel state.
    pub glossary: GlossaryPanel,
}

impl App<IsoTp<VLinkerFs>> {
    /// Open the OBD-II adapter at `adapter_path`, initialize it, and build the app state.
    pub async fn new(adapter_path: String) -> Result<Self> {
        let mut link = VLinkerFs::with_port_name(&adapter_path)?;
        link.connect().await?;

        let executor = CommandExecutor::new(IsoTp::new(link));
        let mut app = Self::with_executor(executor);
        app.executor.transport().set_can_bus(CanBus::HsCan).await?;
        app.connection_status = ConnectionStatus::Connecting;
        Ok(app)
    }
}

impl<T: IsoTpTransport> App<T> {
    /// Build the app state around an already-connected executor (used by tests).
    pub fn with_executor(executor: CommandExecutor<T>) -> Self {
        Self {
            executor,
            active_tab: ActiveTab::Engine,
            paused: false,
            show_help: false,
            connection_status: ConnectionStatus::Disconnected,
            error_message: None,
            toast: None,
            last_panel_update: [None; N_TABS],
            consecutive_errors: [0; N_TABS],
            data_points: 0,
            update_stamps: std::collections::VecDeque::new(),
            last_analytics_persist: None,
            analytics_path: None,
            engine: EnginePanel::new(),
            transmission: TransmissionPanel::new(),
            body: BodyPanel::new(),
            safety: SafetyPanel::new(),
            adas: AdasPanel::new(),
            climate: ClimatePanel::new(),
            infotainment: InfotainmentPanel::new(),
            analytics: AnalyticsPanel::new(),
            health: HealthPanel::new(),
            glossary: GlossaryPanel::new(),
        }
    }

    /// Point the analytics persistence at `path` (defaults to the faraday data dir).
    pub fn set_analytics_path(&mut self, path: std::path::PathBuf) {
        self.analytics_path = Some(path);
    }

    fn effective_interval(&self, tab: ActiveTab) -> Duration {
        let errors = self.consecutive_errors[tab.index()];
        let excess = errors.saturating_sub(BACKOFF_THRESHOLD);
        let multiplier = 2u32.saturating_pow(excess.min(3));
        tab.poll_interval() * multiplier.min(BACKOFF_MAX_MULTIPLIER)
    }

    /// Called once per tick; refreshes every panel whose poll interval has elapsed.
    pub async fn on_tick(&mut self) -> Result<()> {
        if self.paused {
            return Ok(());
        }

        let now = Instant::now();
        let tabs = ActiveTab::all();
        for tab in tabs {
            if tab == ActiveTab::Glossary || tab == ActiveTab::Analytics {
                continue;
            }
            let due = self.last_panel_update[tab.index()]
                .is_none_or(|t| now.duration_since(t) >= self.effective_interval(tab));
            if due {
                let was_active = self.active_tab == tab;
                self.update_tab(tab).await;
                self.last_panel_update[tab.index()] = Some(Instant::now());

                let failed = self.tab_error(tab).is_some();
                if failed {
                    self.consecutive_errors[tab.index()] =
                        self.consecutive_errors[tab.index()].saturating_add(1);
                } else {
                    self.consecutive_errors[tab.index()] = 0;
                    self.data_points += 1;
                    self.update_stamps.push_back(Instant::now());
                }

                if was_active {
                    self.connection_status = if failed {
                        ConnectionStatus::Error
                    } else {
                        ConnectionStatus::Connected
                    };
                    self.error_message = self.tab_error(tab).clone();
                }

                if tab == ActiveTab::Engine && !failed {
                    self.persist_analytics_line();
                }
            }
        }

        self.trim_update_stamps(now);
        Ok(())
    }

    fn tab_error(&self, tab: ActiveTab) -> &Option<String> {
        match tab {
            ActiveTab::Engine => &self.engine.error,
            ActiveTab::Transmission => &self.transmission.error,
            ActiveTab::Body => &self.body.error,
            ActiveTab::Safety => &self.safety.error,
            ActiveTab::Adas => &self.adas.error,
            ActiveTab::Climate => &self.climate.error,
            ActiveTab::Infotainment => &self.infotainment.error,
            ActiveTab::Health => &None,
            ActiveTab::Analytics | ActiveTab::Glossary => &None,
        }
    }

    async fn update_tab(&mut self, tab: ActiveTab) {
        match tab {
            ActiveTab::Engine => {
                self.engine.update(&mut self.executor).await;
                if self.engine.error.is_none() {
                    self.health.record_engine_ok();
                    let snap = self.engine.latest.clone();
                    self.analytics.ingest(&snap, 0.25);
                }
            }
            ActiveTab::Transmission => self.transmission.update(&mut self.executor).await,
            ActiveTab::Body => self.body.update(&mut self.executor).await,
            ActiveTab::Safety => self.safety.update(&mut self.executor).await,
            ActiveTab::Adas => self.adas.update(&mut self.executor).await,
            ActiveTab::Climate => self.climate.update(&mut self.executor).await,
            ActiveTab::Infotainment => self.infotainment.update(&mut self.executor).await,
            ActiveTab::Health => self.health.update(&mut self.executor).await,
            ActiveTab::Analytics | ActiveTab::Glossary => {}
        }
    }

    fn trim_update_stamps(&mut self, now: Instant) {
        while let Some(front) = self.update_stamps.front() {
            if now.duration_since(*front) > Duration::from_secs(1) {
                self.update_stamps.pop_front();
            } else {
                break;
            }
        }
    }

    /// Successful panel updates in the last second (update rate).
    pub fn update_rate(&self) -> f64 {
        self.update_stamps.len() as f64
    }

    fn persist_analytics_line(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last_analytics_persist {
            if now.duration_since(last) < ANALYTICS_PERSIST_INTERVAL {
                return;
            }
        }
        self.last_analytics_persist = Some(now);

        let Some(path) = self.analytics_path.clone().or_else(default_analytics_path) else {
            return;
        };
        let line = analytics_line(&self.engine.latest);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = append_line(&path, &line) {
            warn!("analytics persistence failed: {}", e);
        }
    }

    /// Build the JSONL export records for every panel's current state.
    pub fn export_jsonl_lines(&self) -> Vec<String> {
        let ts = current_millis();
        let mut lines = Vec::new();

        let record = |name: &str, data: serde_json::Value| {
            serde_json::to_string(&ExportRecord {
                record: name,
                timestamp_ms: ts,
                data,
            })
            .expect("export record serializes")
        };

        let e = &self.engine.latest;
        lines.push(record(
            "engine",
            serde_json::json!({
                "rpm": e.rpm, "speed_kmh": e.speed, "coolant_temp_c": e.coolant_temp,
                "engine_load_pct": e.engine_load, "throttle_pct": e.throttle_pos,
                "rel_throttle_pct": e.rel_throttle_pos, "maf_gps": e.maf_rate,
                "intake_temp_c": e.intake_temp, "oil_temp_c": e.oil_temp,
                "stft_b1_pct": e.stft_b1, "ltft_b1_pct": e.ltft_b1,
                "stft_b2_pct": e.stft_b2, "ltft_b2_pct": e.ltft_b2,
                "timing_advance_deg": e.timing_advance,
                "o2_b1s1_v": e.o2_b1s1, "o2_b1s2_v": e.o2_b1s2,
                "egr_cmd_pct": e.egr_commanded, "egr_error_pct": e.egr_error,
                "fuel_rate_lph": e.fuel_rate, "driver_torque_pct": e.driver_torque,
                "engine_torque_pct": e.engine_torque, "battery_v": e.battery_voltage,
                "oil_life_pct": e.oil_life, "misfires": e.misfire_counts,
            }),
        ));

        let t = &self.transmission.data;
        lines.push(record(
            "transmission",
            serde_json::json!({
                "fluid_temp_c": t.fluid_temp, "current_gear": t.current_gear,
                "commanded_gear": t.commanded_gear, "tc_slip_rpm": t.tc_slip,
                "line_pressure_kpa": t.line_pressure,
                "solenoids": t.solenoids,
            }),
        ));

        let b = &self.body.data;
        lines.push(record(
            "body",
            serde_json::json!({
                "battery_v": b.battery_voltage, "alternator_duty_pct": b.alternator_duty,
                "door_ajar_mask": b.door_ajar, "lighting_circuits_mask": b.lighting_circuits,
                "hvac_blower_pct": b.hvac_blower,
            }),
        ));

        let s = &self.safety.data;
        lines.push(record(
            "safety",
            serde_json::json!({
                "wheel_speeds_kmh": [s.wheel_speed_fl, s.wheel_speed_fr, s.wheel_speed_rl, s.wheel_speed_rr],
                "yaw_rate_dps": s.yaw_rate,
                "lateral_accel_g": s.lateral_accel, "seatbelt_mask": s.seatbelt_status,
                "squib_mask": s.airbag_squib,
            }),
        ));

        let a = &self.adas.data;
        lines.push(record(
            "adas",
            serde_json::json!({
                "sensors_front_cm": a.sensors_front, "sensors_rear_cm": a.sensors_rear,
                "camera_status": a.camera_status, "detection_confidence_pct": a.detection_confidence,
            }),
        ));

        let c = &self.climate.data;
        lines.push(record(
            "climate",
            serde_json::json!({
                "cabin_temp_driver_c": c.cabin_temp_driver, "cabin_temp_pass_c": c.cabin_temp_pass,
                "blend_driver_pct": c.blend_driver, "blend_pass_pct": c.blend_pass,
                "evap_temp_c": c.evap_temp, "refrigerant_pressure_kpa": c.refrigerant_pressure,
                "compressor_load_pct": c.compressor_load, "blower_pct": c.blower_speed,
            }),
        ));

        let i = &self.infotainment.data;
        lines.push(record(
            "infotainment",
            serde_json::json!({
                "gps_satellites": i.gps_satellites, "gps_fix": i.gps_fix,
                "cellular_rssi_dbm": i.cellular_rssi, "bt_device_count": i.bt_device_count,
                "software_version": i.software_version,
            }),
        ));

        lines.push(record(
            "health",
            serde_json::json!({
                "modules": self.health.modules.iter().map(|m| serde_json::json!({
                    "module": m.module.name(),
                    "status": m.status_label().0,
                    "voltage": m.voltage,
                    "software_version": m.software_version,
                })).collect::<Vec<_>>(),
            }),
        ));

        lines
    }

    /// Switch to the given tab immediately.
    pub fn goto_tab(&mut self, tab: ActiveTab) {
        self.active_tab = tab;
    }

    /// Advance to the next tab, wrapping at the end.
    pub fn next_tab(&mut self) {
        self.active_tab = self.active_tab.next();
    }

    /// Go back to the previous tab, wrapping at the start.
    pub fn prev_tab(&mut self) {
        self.active_tab = self.active_tab.prev();
    }

    /// Toggle the data-refresh pause state.
    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
    }

    /// Toggle the `?` help overlay.
    pub fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    /// Reset all panel data and poll timestamps to their initial state.
    pub fn reset_data(&mut self) {
        self.engine = EnginePanel::new();
        self.transmission = TransmissionPanel::new();
        self.body = BodyPanel::new();
        self.safety = SafetyPanel::new();
        self.adas = AdasPanel::new();
        self.climate = ClimatePanel::new();
        self.infotainment = InfotainmentPanel::new();
        self.analytics = AnalyticsPanel::new();
        self.health = HealthPanel::new();
        self.glossary = GlossaryPanel::new();
        self.last_panel_update = [None; N_TABS];
        self.consecutive_errors = [0; N_TABS];
        self.error_message = None;
    }

    /// Return the most recently read battery voltage from the engine panel.
    pub fn battery_voltage(&self) -> Option<f64> {
        self.engine.battery_voltage()
    }

    /// Return the context-sensitive help string for the currently active tab.
    pub fn active_help_text(&self) -> &str {
        match self.active_tab {
            ActiveTab::Engine => self.engine.help_text(),
            ActiveTab::Transmission => self.transmission.help_text(),
            ActiveTab::Body => self.body.help_text(),
            ActiveTab::Safety => self.safety.help_text(),
            ActiveTab::Adas => self.adas.help_text(),
            ActiveTab::Climate => self.climate.help_text(),
            ActiveTab::Infotainment => self.infotainment.help_text(),
            ActiveTab::Analytics => self.analytics.help_text(),
            ActiveTab::Health => self.health.help_text(),
            ActiveTab::Glossary => self.glossary.help_text(),
        }
    }

    /// Scroll the glossary panel up by one line.
    pub fn scroll_glossary_up(&mut self) {
        self.glossary.scroll_up();
    }

    /// Scroll the glossary panel down by one line.
    pub fn scroll_glossary_down(&mut self) {
        self.glossary.scroll_down();
    }
}

fn default_analytics_path() -> Option<std::path::PathBuf> {
    std::env::var("XDG_DATA_HOME")
        .ok()
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .map(|h| std::path::PathBuf::from(h).join(".local").join("share"))
        })
        .map(|base| base.join("faraday").join("analytics.jsonl"))
}

fn append_line(path: &std::path::Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{}", line)
}

fn current_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Build one analytics JSONL record from the latest engine snapshot.
pub fn analytics_line(snapshot: &crate::panels::engine::EngineSnapshot) -> String {
    let e = snapshot;
    let record = serde_json::json!({
        "record": "analytics",
        "timestamp_ms": current_millis(),
        "rpm": e.rpm,
        "speed_kmh": e.speed,
        "coolant_temp_c": e.coolant_temp,
        "battery_v": e.battery_voltage,
        "fuel_rate_lph": e.fuel_rate,
        "misfires": e.misfire_counts,
    });
    serde_json::to_string(&record).expect("analytics record serializes")
}

#[cfg(test)]
mod tests;
