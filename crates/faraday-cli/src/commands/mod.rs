//! CLI command dispatch.

use anyhow::Result;
use faraday_core::{
    commands::CommandExecutor,
    link::{vlinker::VLinkerFs, LinkLayer},
    transport::isotp::IsoTp,
};

pub mod asbuilt;
pub mod asbuilt_write;
pub mod clear_dtc;
pub mod ecu_info;
pub mod live;
pub mod profile;
pub mod read_did;
pub mod read_dtc;
pub mod session;
pub mod vin;

/// Opens the vLinker FS adapter at `adapter_path` and returns a ready [`CommandExecutor`].
pub type AppExecutor = CommandExecutor<IsoTp<Box<dyn LinkLayer>>>;

pub async fn create_executor(adapter_path: String) -> Result<AppExecutor> {
    let mut vlinker = VLinkerFs::with_port_name(&adapter_path)?;
    vlinker.connect().await?;
    Ok(CommandExecutor::new(IsoTp::new(Box::new(vlinker))))
}
