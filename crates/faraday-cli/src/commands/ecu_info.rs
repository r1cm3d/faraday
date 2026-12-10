//! ECU identification command.

use crate::{
    cli::ModuleArg,
    commands::create_executor,
    output::{EcuInfoOutput, OutputFormat, OutputFormatter},
};
use anyhow::Result;
use faraday_core::Module;

pub async fn execute(
    adapter_path: String,
    module_arg: ModuleArg,
    format: OutputFormat,
) -> Result<()> {
    let module: Module = module_arg.into();
    let mut executor = create_executor(adapter_path).await?;

    let info = executor.read_ecu_info(module).await?;

    let mut formatter = OutputFormatter::new(format);
    formatter.print_ecu_info(&EcuInfoOutput {
        module: format!("{:?}", info.module),
        software_number: info.software_number,
        hardware_number: info.hardware_number,
        supplier_id: info.supplier_id,
        manufacturing_date: info.manufacturing_date,
        serial_number: info.serial_number,
    })?;

    Ok(())
}
