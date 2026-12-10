//! CLI command dispatch.

use anyhow::Result;
use faraday_core::{commands::CommandExecutor, link::LinkLayer, transport::isotp::IsoTp};

pub mod asbuilt;
pub mod asbuilt_write;
pub mod cal_info;
pub mod clear_dtc;
pub mod ecu_info;
pub mod freeze_frame;
pub mod live;
pub mod obd_monitoring;
pub mod profile;
pub mod read_did;
pub mod read_dtc;
pub mod session;
pub mod vin;

/// Opens the adapter at `adapter_path` with automatic STN/ELM327 detection and returns a ready executor.
pub type AppExecutor = CommandExecutor<IsoTp<Box<dyn LinkLayer>>>;

pub async fn create_executor(adapter_path: String) -> Result<AppExecutor> {
    let link = faraday_core::link::open_adapter(&adapter_path).await?;
    Ok(CommandExecutor::new(IsoTp::new(Box::new(link))))
}
