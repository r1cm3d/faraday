//! UDS read-data-by-identifier command.

use crate::{
    cli::ModuleArg,
    commands::create_executor,
    output::{OutputFormat, OutputFormatter},
};
use anyhow::Result;
use faraday_core::{protocol::uds::DataIdentifier, Module};

pub async fn execute(
    adapter_path: String,
    module_arg: ModuleArg,
    did_string: String,
    format: OutputFormat,
) -> Result<()> {
    let mut executor = create_executor(adapter_path).await?;
    let mut formatter = OutputFormatter::new(format);
    let module: Module = module_arg.into();

    let did_value = u16::from_str_radix(did_string.trim_start_matches("0x"), 16)
        .map_err(|_| anyhow::anyhow!("Invalid DID: {}", did_string))?;

    let did = DataIdentifier(did_value);

    if format == OutputFormat::Text {
        formatter.print_info(&format!(
            "Reading DID {:04X} from {:?}...",
            did_value, module
        ))?;
    }

    let data = executor
        .read_data_by_identifier(module.request_id(), module.response_id(), did)
        .await?;

    formatter.print_did_data(&format!("{:?}", module), did_value, &data)?;

    Ok(())
}
