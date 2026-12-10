//! On-board monitoring test results (Mode 06) command.

use crate::{
    cli::ModuleArg,
    commands::create_executor,
    output::{OutputFormat, OutputFormatter},
};
use anyhow::{anyhow, Result};
use faraday_core::Module;

pub async fn execute(
    adapter_path: String,
    module_arg: ModuleArg,
    mid_string: String,
    format: OutputFormat,
) -> Result<()> {
    let mut executor = create_executor(adapter_path).await?;
    let mut formatter = OutputFormatter::new(format);
    let module: Module = module_arg.into();

    let mid = u8::from_str_radix(mid_string.trim_start_matches("0x"), 16)
        .map_err(|_| anyhow!("Invalid MID: {}", mid_string))?;

    let results = executor.read_monitoring_results(module, mid).await?;

    match format {
        OutputFormat::Json => {
            println!(
                "{}",
                serde_json::to_string_pretty(&results).expect("monitor results serialize")
            );
        }
        _ => {
            formatter.print_header(&format!(
                "On-board monitoring results (MID {:02X}): {} test(s)",
                mid,
                results.len()
            ))?;
            for r in &results {
                let min = r
                    .min
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "N/A".to_string());
                let max = r
                    .max
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "N/A".to_string());
                formatter.print_info(&format!(
                    "  TID {:02X} (unit {:02X}): value {} [min {} / max {}]",
                    r.tid, r.unit, r.value, min, max
                ))?;
            }
        }
    }

    Ok(())
}
