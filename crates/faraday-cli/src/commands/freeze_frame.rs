//! Freeze frame (Mode 02) read command.

use crate::{cli::ModuleArg, commands::create_executor, output::OutputFormat};
use anyhow::{anyhow, Result};
use faraday_core::{protocol::j1979::Pid, Module};

pub async fn execute(
    adapter_path: String,
    module_arg: ModuleArg,
    pid_string: String,
    format: OutputFormat,
) -> Result<()> {
    let mut executor = create_executor(adapter_path).await?;
    let module: Module = module_arg.into();

    let pid_value = u8::from_str_radix(pid_string.trim_start_matches("0x"), 16)
        .map_err(|_| anyhow!("Invalid PID: {}", pid_string))?;
    let pid = Pid(pid_value);

    let value = executor.read_freeze_frame(module, pid).await?;

    match format {
        OutputFormat::Json => {
            println!(
                "{}",
                serde_json::to_string_pretty(&value).expect("PID value serializes")
            );
        }
        OutputFormat::Raw => {
            println!("{}", hex::encode_upper(&value.raw_value));
        }
        OutputFormat::Text => match (&value.interpreted_value, &value.unit) {
            (Some(v), Some(unit)) => println!("Freeze frame PID {:02X}: {:.2} {}", pid.0, v, unit),
            (Some(v), None) => println!("Freeze frame PID {:02X}: {:.2}", pid.0, v),
            _ => println!(
                "Freeze frame PID {:02X}: {} (raw)",
                pid.0,
                hex::encode_upper(&value.raw_value)
            ),
        },
    }

    Ok(())
}
