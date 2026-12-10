use super::CommandExecutor;
use crate::{
    protocol::j1979::{Dtc, MonitorTestResult, O2SensorReading, Pid, PidValue, J1979},
    transport::IsoTpTransport,
    DtcKind, Module, Result,
};
use tracing::info;

impl<T: IsoTpTransport> CommandExecutor<T> {
    /// Reads confirmed (stored) DTCs from the specified module via Mode 03.
    pub async fn read_stored_dtcs(&mut self, module: Module) -> Result<Vec<Dtc>> {
        info!("Reading stored DTCs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_stored_dtcs(module.request_id(), module.response_id())
            .await
    }

    /// Reads the freeze frame (Mode 02) snapshot for `pid` from the specified module.
    pub async fn read_freeze_frame(&mut self, module: Module, pid: Pid) -> Result<PidValue> {
        info!("Reading freeze frame PID {:#04X} from {:?}", pid.0, module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_freeze_frame(module.request_id(), module.response_id(), pid)
            .await
    }

    /// Reads one O2 sensor monitoring result (Mode 05) from the specified module.
    pub async fn read_o2_sensor(&mut self, module: Module, sensor: u8) -> Result<O2SensorReading> {
        info!("Reading O2 sensor {} from {:?}", sensor, module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_o2_sensor(module.request_id(), module.response_id(), sensor)
            .await
    }

    /// Reads on-board monitoring test results (Mode 06) for `mid` from the specified module.
    pub async fn read_monitoring_results(
        &mut self,
        module: Module,
        mid: u8,
    ) -> Result<Vec<MonitorTestResult>> {
        info!(
            "Reading monitoring results MID {:#04X} from {:?}",
            mid, module
        );
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_monitoring_results(module.request_id(), module.response_id(), mid)
            .await
    }

    /// Reads calibration identifiers (Mode 09 PID 04) from the specified module.
    pub async fn read_calibration_ids(&mut self, module: Module) -> Result<Vec<String>> {
        info!("Reading calibration IDs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_calibration_ids(module.request_id(), module.response_id())
            .await
    }

    /// Reads calibration verification numbers (Mode 09 PID 06) from the specified module.
    pub async fn read_cvns(&mut self, module: Module) -> Result<Vec<String>> {
        info!("Reading CVNs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_cvns(module.request_id(), module.response_id())
            .await
    }

    /// Requests an on-board control operation (Mode 08) from the specified module.
    ///
    /// Control operations actuate vehicle hardware; callers must ensure the
    /// vehicle is in a safe state. There is deliberately no CLI exposure.
    pub async fn control_operation(&mut self, module: Module, tid: u8, data: &[u8]) -> Result<()> {
        info!(
            "Requesting control operation TID {:#04X} on {:?}",
            tid, module
        );
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .control_operation(module.request_id(), module.response_id(), tid, data)
            .await
    }

    /// Reads pending (not yet confirmed) DTCs from the specified module via Mode 07.
    pub async fn read_pending_dtcs(&mut self, module: Module) -> Result<Vec<Dtc>> {
        info!("Reading pending DTCs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_pending_dtcs(module.request_id(), module.response_id())
            .await
    }

    /// Reads permanent DTCs (cannot be cleared by Mode 04) via Mode 0A.
    pub async fn read_permanent_dtcs(&mut self, module: Module) -> Result<Vec<Dtc>> {
        info!("Reading permanent DTCs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .read_permanent_dtcs(module.request_id(), module.response_id())
            .await
    }

    /// Clears all diagnostic trouble codes from the specified module via Mode 04.
    pub async fn clear_dtcs(&mut self, module: Module) -> Result<()> {
        info!("Clearing DTCs from {:?}", module);
        self.select_bus(module).await?;
        let mut j1979 = J1979::new(&mut self.transport);
        j1979
            .clear_dtcs(module.request_id(), module.response_id())
            .await
    }

    /// Reads DTCs of the requested kind from the specified module.
    pub async fn read_dtcs(&mut self, module: Module, kind: DtcKind) -> Result<Vec<Dtc>> {
        match kind {
            DtcKind::Stored => self.read_stored_dtcs(module).await,
            DtcKind::Pending => self.read_pending_dtcs(module).await,
            DtcKind::Permanent => self.read_permanent_dtcs(module).await,
        }
    }
}
