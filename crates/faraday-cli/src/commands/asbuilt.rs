//! As-built dump, list, diff, and feature display commands.

use anyhow::{anyhow, Result};
use faraday_asbuilt::{decoder::AsBuiltDecoder, snapshot as snap, AsBuiltBlock, FeatureValue};
use faraday_core::Module;

use crate::{
    cli::{AsBuiltAction, ModuleArg},
    commands::create_executor,
    output::{
        DiffBlockOutput, DiffFeatureOutput, DiffOutput, FeatureListEntry, OutputFormat,
        OutputFormatter,
    },
};

pub async fn execute(adapter_path: String, action: AsBuiltAction) -> Result<()> {
    match action {
        AsBuiltAction::Dump { module, output } => dump(adapter_path, module, output).await,
        AsBuiltAction::List { module, output } => list(adapter_path, module, output).await,
        AsBuiltAction::Diff {
            module,
            snapshot,
            output,
        } => diff(adapter_path, module, snapshot, output).await,
        AsBuiltAction::Show {
            module,
            feature,
            output,
        } => show(adapter_path, module, feature, output).await,
        AsBuiltAction::Write {
            module,
            feature,
            value,
            commit,
            yes,
        } => super::asbuilt_write::write(adapter_path, module, feature, value, commit, yes).await,
        AsBuiltAction::Snapshot { module, output } => {
            super::asbuilt_write::snapshot(adapter_path, module, output).await
        }
        AsBuiltAction::Restore {
            snapshot,
            commit,
            yes,
        } => super::asbuilt_write::restore(adapter_path, snapshot, commit, yes).await,
    }
}

/// Reads every catalogued block of the module and decodes its features.
async fn read_decoded_blocks(
    adapter_path: String,
    module: Module,
    module_arg: &ModuleArg,
) -> Result<Vec<(AsBuiltBlock, Vec<FeatureValue>)>> {
    let blocks = super::asbuilt_write::known_blocks(module_arg);
    if blocks.is_empty() {
        return Err(anyhow!(
            "no as-built blocks defined for module {:?}",
            module
        ));
    }

    let mut executor = create_executor(adapter_path).await?;
    let mut populated: Vec<(AsBuiltBlock, Vec<FeatureValue>)> = Vec::new();

    for mut block in blocks {
        let raw = executor.read_asbuilt_block(module, block.did).await?;
        block.data = raw;
        let features = AsBuiltDecoder::decode_block(&block)
            .map_err(|e| anyhow!("decode error for {}: {}", block.id, e))?;
        populated.push((block, features));
    }

    Ok(populated)
}

async fn dump(adapter_path: String, module_arg: ModuleArg, format: OutputFormat) -> Result<()> {
    let module: Module = module_arg.into();
    let populated = read_decoded_blocks(adapter_path, module, &module_arg).await?;

    let mut formatter = OutputFormatter::new(format);
    formatter.print_asbuilt_dump(&populated)?;
    Ok(())
}

async fn list(adapter_path: String, module_arg: ModuleArg, format: OutputFormat) -> Result<()> {
    let module: Module = module_arg.into();
    let populated = read_decoded_blocks(adapter_path, module, &module_arg).await?;

    let entries: Vec<FeatureListEntry> = populated
        .iter()
        .flat_map(|(block, features)| {
            features.iter().map(move |fv| FeatureListEntry {
                name: fv.feature.name.clone(),
                description: fv.feature.description.clone(),
                value: fv.interpreted_value.clone(),
                raw: fv.raw_value,
                block: block.id.to_string(),
            })
        })
        .collect();

    let mut formatter = OutputFormatter::new(format);
    formatter.print_feature_list(&entries)?;
    Ok(())
}

async fn diff(
    adapter_path: String,
    module_arg: ModuleArg,
    snapshot_path: std::path::PathBuf,
    format: OutputFormat,
) -> Result<()> {
    let module: Module = module_arg.into();
    let loaded = snap::load_snapshot(&snapshot_path)
        .map_err(|e| anyhow!("failed to load snapshot: {}", e))?;

    let vehicle_blocks = read_decoded_blocks(adapter_path, module, &module_arg).await?;

    let mut diff_blocks: Vec<DiffBlockOutput> = Vec::new();

    for (vehicle_block, vehicle_features) in &vehicle_blocks {
        let snapshot_block = loaded.blocks.iter().find(|b| b.did == vehicle_block.did);

        let (snapshot_hex, snapshot_features): (String, Vec<FeatureValue>) = match snapshot_block {
            Some(b) => {
                let features = AsBuiltDecoder::decode_block(b)
                    .map_err(|e| anyhow!("decode error for {}: {}", b.id, e))?;
                (hex::encode_upper(&b.data), features)
            }
            None => (String::from("(absent)"), Vec::new()),
        };

        let vehicle_hex = hex::encode_upper(&vehicle_block.data);
        let changed = snapshot_block
            .map(|b| b.data != vehicle_block.data)
            .unwrap_or(true);

        let mut feature_diffs: Vec<DiffFeatureOutput> = Vec::new();
        if changed {
            for fv in vehicle_features {
                let snapshot_value = snapshot_features
                    .iter()
                    .find(|s| s.feature.name == fv.feature.name)
                    .map(|s| s.interpreted_value.clone())
                    .unwrap_or_else(|| "(absent)".to_string());
                if snapshot_value != fv.interpreted_value {
                    feature_diffs.push(DiffFeatureOutput {
                        name: fv.feature.name.clone(),
                        snapshot_value,
                        vehicle_value: fv.interpreted_value.clone(),
                    });
                }
            }
        }

        diff_blocks.push(DiffBlockOutput {
            id: vehicle_block.id.to_string(),
            did: vehicle_block.did,
            changed,
            vehicle_hex,
            snapshot_hex,
            features: feature_diffs,
        });
    }

    let diff = DiffOutput {
        module: format!("{:?}", module),
        snapshot: snapshot_path.display().to_string(),
        blocks: diff_blocks,
    };

    let mut formatter = OutputFormatter::new(format);
    formatter.print_diff(&diff)?;
    Ok(())
}

async fn show(
    adapter_path: String,
    module_arg: ModuleArg,
    feature_name: String,
    format: OutputFormat,
) -> Result<()> {
    let module: Module = module_arg.into();
    let blocks = super::asbuilt_write::known_blocks(&module_arg);

    if blocks.is_empty() {
        return Err(anyhow!(
            "no as-built blocks defined for module {:?}",
            module
        ));
    }

    let mut executor = create_executor(adapter_path).await?;

    for mut block in blocks {
        let raw = executor.read_asbuilt_block(module, block.did).await?;
        block.data = raw;
        let features = AsBuiltDecoder::decode_block(&block)
            .map_err(|e| anyhow!("decode error for {}: {}", block.id, e))?;

        if let Some(fv) = features.iter().find(|fv| fv.feature.name == feature_name) {
            let mut formatter = OutputFormatter::new(format);
            formatter.print_asbuilt_feature(&format!("{:?}", module), fv)?;
            return Ok(());
        }
    }

    Err(anyhow!("unknown feature: {}", feature_name))
}
