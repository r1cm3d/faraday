//! Profile validation and apply commands.

use anyhow::{anyhow, bail, Result};
use std::path::PathBuf;

use crate::{
    audit::AuditOperation,
    cli::{ModuleArg, ProfileAction},
    commands::asbuilt_write::{
        append_audit, capture_module_snapshot, encode_new_data, find_feature, known_blocks,
        restore_module_snapshot,
    },
    output::{OutputFormat, OutputFormatter},
    profile::Profile,
};

/// One resolved feature write pending execution.
struct PlannedWrite {
    module_arg: ModuleArg,
    module: faraday_core::Module,
    did: u16,
    feature_name: String,
    current_data: Vec<u8>,
    new_data: Vec<u8>,
}

pub async fn execute(adapter_path: String, action: ProfileAction) -> Result<()> {
    match action {
        ProfileAction::Apply { file, commit, yes } => apply(adapter_path, file, commit, yes).await,
        ProfileAction::Validate { file } => validate(file),
    }
}

pub fn validate(path: PathBuf) -> Result<()> {
    let profile = Profile::load(&path)?;

    let mut errors: Vec<String> = Vec::new();
    let mut ok_count = 0usize;

    for (module_str, features) in &profile.modules {
        let module_arg = match parse_module_arg(module_str) {
            Some(m) => m,
            None => {
                errors.push(format!("unknown module: {}", module_str));
                continue;
            }
        };

        let blocks = known_blocks(&module_arg);

        for (feature_name, value) in features {
            let value_str = yaml_value_to_str(value);
            match find_feature(&blocks, feature_name) {
                Some((_, feature)) => {
                    match super::asbuilt_write::parse_value(&feature, &value_str) {
                        Ok(_) => {
                            println!("  ok  {}.{} = {}", module_str, feature_name, value_str);
                            ok_count += 1;
                        }
                        Err(e) => {
                            errors.push(format!(
                                "{}.{} = {}: {}",
                                module_str, feature_name, value_str, e
                            ));
                        }
                    }
                }
                None => {
                    errors.push(format!("unknown feature: {}.{}", module_str, feature_name));
                }
            }
        }
    }

    if errors.is_empty() {
        println!("\nProfile valid ({} features)", ok_count);
        Ok(())
    } else {
        for e in &errors {
            eprintln!("error: {}", e);
        }
        bail!("profile validation failed ({} errors)", errors.len());
    }
}

pub async fn apply(adapter_path: String, path: PathBuf, commit: bool, yes: bool) -> Result<()> {
    let profile = Profile::load(&path)?;

    validate(path.clone())?;

    let mut fmt = OutputFormatter::new(OutputFormat::Text);
    fmt.print_header(&format!("Profile apply: {}", path.display()))?;

    if let Some(v) = &profile.vehicle {
        if let Some(model) = &v.model {
            println!("  Model: {}", model);
        }
    }

    let total: usize = profile.modules.values().map(|f| f.len()).sum();
    println!("  Features to write: {}", total);
    if !commit {
        println!("  Mode: dry run (pass --commit to write to the vehicle)");
    }

    let mut executor = super::create_executor(adapter_path).await?;

    if let Some(expected_vin) = profile.vehicle.as_ref().and_then(|v| v.vin.clone()) {
        let vehicle_vin = executor.read_vin_uds(faraday_core::Module::Pcm).await?;
        if !vehicle_vin.eq_ignore_ascii_case(&expected_vin) {
            bail!(
                "profile VIN {} does not match vehicle VIN {}; refusing to apply",
                expected_vin,
                vehicle_vin
            );
        }
        println!("  VIN guard: vehicle VIN matches profile");
    }

    let planned = plan_writes(&mut executor, &profile, commit).await?;

    if planned.is_empty() {
        bail!("profile contains no writable features");
    }

    if !commit {
        for w in &planned {
            println!(
                "  would write {}.{} (DID {:04X}): {} -> {}",
                module_arg_name(w.module_arg),
                w.feature_name,
                w.did,
                hex::encode_upper(&w.current_data),
                hex::encode_upper(&w.new_data)
            );
        }
        fmt.print_info("[DRY RUN] no changes written to vehicle")?;
        return Ok(());
    }

    if !yes && !confirm(&format!("Apply {} feature(s) to vehicle?", planned.len()))? {
        println!("Aborted.");
        return Ok(());
    }

    let mut snapshots = std::collections::HashMap::new();
    for w in &planned {
        let entry = snapshots.entry(w.module);
        if let std::collections::hash_map::Entry::Vacant(vacant) = entry {
            let (snapshot, snapshot_path) =
                capture_module_snapshot(&mut executor, w.module_arg).await?;
            fmt.print_info(&format!(
                "Full-module snapshot saved: {} ({} blocks)",
                snapshot_path.display(),
                snapshot.blocks.len()
            ))?;
            vacant.insert(snapshot);
        }
    }

    let mut applied = 0usize;
    let mut results: Vec<(String, String)> = Vec::new();

    for w in planned {
        let label = format!("{}.{}", module_arg_name(w.module_arg), w.feature_name);
        match executor
            .write_asbuilt_block(w.module, w.did, &w.new_data)
            .await
        {
            Ok(_) => {
                results.push((label.clone(), "ok".to_string()));
                append_audit(
                    AuditOperation::Write,
                    w.module,
                    w.did,
                    &w.current_data,
                    &w.new_data,
                    false,
                    "ok",
                )?;
                applied += 1;
            }
            Err(e) => {
                results.push((label.clone(), format!("failed: {}", e)));
                append_audit(
                    AuditOperation::Write,
                    w.module,
                    w.did,
                    &w.current_data,
                    &w.new_data,
                    false,
                    &format!("error: {}", e),
                )?;

                fmt.print_error(&format!("{} failed: {}", label, e))?;
                fmt.print_info("Rolling back all affected modules from snapshots...")?;
                rollback_all(&mut executor, &snapshots).await?;
                return Err(anyhow!(
                    "profile apply aborted after {} failure; all written features were rolled back",
                    label
                ));
            }
        }
    }

    for (label, outcome) in &results {
        if outcome == "ok" {
            fmt.print_success(&format!("{}: written", label))?;
        } else {
            fmt.print_error(&format!("{}: {}", label, outcome))?;
        }
    }

    println!("\nSummary: {} written, 0 failed", applied);
    Ok(())
}

/// Reads current block data per affected module and encodes every requested feature.
async fn plan_writes(
    executor: &mut super::AppExecutor,
    profile: &Profile,
    commit: bool,
) -> Result<Vec<PlannedWrite>> {
    let mut planned: Vec<PlannedWrite> = Vec::new();
    let mut checked_modules: std::collections::HashSet<faraday_core::Module> =
        std::collections::HashSet::new();

    for (module_str, features) in &profile.modules {
        let module_arg = parse_module_arg(module_str)
            .ok_or_else(|| anyhow!("unknown module: {}", module_str))?;
        let module: faraday_core::Module = module_arg.into();
        let blocks = known_blocks(&module_arg);

        if blocks.is_empty() {
            bail!(
                "no as-built catalog for module {}; cannot apply features",
                module_str
            );
        }

        if commit && checked_modules.insert(module) {
            executor.ensure_write_preconditions(module).await?;
        }

        let mut current: std::collections::HashMap<u16, Vec<u8>> = std::collections::HashMap::new();
        for block in &blocks {
            let data = executor.read_asbuilt_block(module, block.did).await?;
            current.insert(block.did, data);
        }

        for (feature_name, value) in features {
            let value_str = yaml_value_to_str(value);
            let (mut block, feature) = find_feature(&blocks, feature_name)
                .ok_or_else(|| anyhow!("unknown feature: {}", feature_name))?;
            let current_data = current
                .remove(&block.did)
                .ok_or_else(|| anyhow!("missing block data for DID {:04X}", block.did))?;
            block.data = current_data.clone();
            let new_data = encode_new_data(&feature, &current_data, block.checksum, &value_str)?;

            planned.push(PlannedWrite {
                module_arg,
                module,
                did: block.did,
                feature_name: feature_name.clone(),
                current_data,
                new_data,
            });
        }
    }

    Ok(planned)
}

/// Restores every affected module from its pre-apply snapshot.
async fn rollback_all(
    executor: &mut super::AppExecutor,
    snapshots: &std::collections::HashMap<faraday_core::Module, faraday_asbuilt::AsBuiltSnapshot>,
) -> Result<()> {
    for (module, snapshot) in snapshots {
        match restore_module_snapshot(executor, *module, snapshot).await {
            Ok(count) => println!("  rolled back {:?}: {} block(s) restored", module, count),
            Err(e) => {
                return Err(anyhow!(
                    "rollback of {:?} failed: {}; the snapshot must be restored manually (asbuilt restore)",
                    module,
                    e
                ));
            }
        }
    }
    Ok(())
}

fn module_arg_name(module_arg: ModuleArg) -> &'static str {
    match module_arg {
        ModuleArg::Pcm => "pcm",
        ModuleArg::Tcm => "tcm",
        ModuleArg::Abs => "abs",
        ModuleArg::Rcm => "rcm",
        ModuleArg::Pscm => "pscm",
        ModuleArg::Bcm => "bcm",
        ModuleArg::Ipc => "ipc",
        ModuleArg::Apim => "apim",
        ModuleArg::Pam => "pam",
        ModuleArg::Dsm => "dsm",
        ModuleArg::Hvac => "hvac",
    }
}

fn parse_module_arg(s: &str) -> Option<ModuleArg> {
    match s.to_ascii_lowercase().as_str() {
        "pcm" => Some(ModuleArg::Pcm),
        "tcm" => Some(ModuleArg::Tcm),
        "abs" => Some(ModuleArg::Abs),
        "rcm" => Some(ModuleArg::Rcm),
        "pscm" => Some(ModuleArg::Pscm),
        "bcm" => Some(ModuleArg::Bcm),
        "ipc" => Some(ModuleArg::Ipc),
        "apim" => Some(ModuleArg::Apim),
        "pam" => Some(ModuleArg::Pam),
        "dsm" => Some(ModuleArg::Dsm),
        "hvac" => Some(ModuleArg::Hvac),
        _ => None,
    }
}

fn yaml_value_to_str(value: &serde_yaml::Value) -> String {
    match value {
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        other => format!("{:?}", other),
    }
}

fn confirm(prompt: &str) -> Result<bool> {
    use std::io::{self, Write};
    print!("{} [y/N] ", prompt);
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("y"))
}
