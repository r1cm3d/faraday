//! Calibration identifiers and verification numbers (Mode 09) command.

use crate::{
    cli::ModuleArg,
    commands::create_executor,
    output::{OutputFormat, OutputFormatter},
};
use anyhow::Result;
use faraday_core::Module;
use serde::Serialize;

#[derive(Serialize)]
struct CalInfoOutput {
    module: String,
    cal_ids: Vec<String>,
    cvns: Vec<String>,
}

pub async fn execute(
    adapter_path: String,
    module_arg: ModuleArg,
    format: OutputFormat,
) -> Result<()> {
    let mut executor = create_executor(adapter_path).await?;
    let mut formatter = OutputFormatter::new(format);
    let module: Module = module_arg.into();

    let cal_ids = executor.read_calibration_ids(module).await?;
    let cvns = executor.read_cvns(module).await?;

    match format {
        OutputFormat::Json => {
            let output = CalInfoOutput {
                module: format!("{:?}", module),
                cal_ids,
                cvns,
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&output).expect("cal info serializes")
            );
        }
        _ => {
            formatter.print_header(&format!("Calibration info for {:?}", module))?;
            for id in &cal_ids {
                formatter.print_info(&format!("  CalID: {}", id))?;
            }
            for cvn in &cvns {
                formatter.print_info(&format!("  CVN: {}", cvn))?;
            }
        }
    }

    Ok(())
}
