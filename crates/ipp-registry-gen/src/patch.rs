use std::{collections::BTreeMap, fs, io::Read};

use flickzeug::{ApplyConfig, FuzzyConfig};
use miette::{Context, IntoDiagnostic};

use crate::args::Args;

pub fn apply_patches_to_source(
  args: &Args,
  source: &str,
) -> miette::Result<String> {
  let patch_dir_path = args.patch_dir_path()?;
  tracing::info!(
    "loading patches from directory: {}",
    patch_dir_path.display()
  );

  let patch_dir = fs::read_dir(&patch_dir_path)
    .into_diagnostic()
    .with_context(|| {
      format!(
        "failed to open patch directory: {}",
        patch_dir_path.display()
      )
    })?;

  let mut patch_texts = BTreeMap::new();
  for patch_file_res in patch_dir {
    let patch_file_entry =
      patch_file_res.into_diagnostic().with_context(|| {
        format!(
          "failed to read directory entry in patch directory: {}",
          patch_dir_path.display()
        )
      })?;

    let patch_file_path = patch_file_entry.path();

    if !patch_file_path.extension().is_some_and(|e| e == "patch") {
      tracing::warn!(
        "skipping file that doesn't end in `.patch`: {}",
        patch_file_path.display()
      );
      continue;
    }

    let mut patch_file = fs::File::open(&patch_file_path)
      .into_diagnostic()
      .with_context(|| {
        format!("failed to open patch file: {}", patch_file_path.display())
      })?;

    let mut patch_text = String::new();
    patch_file
      .read_to_string(&mut patch_text)
      .into_diagnostic()
      .with_context(|| {
        format!(
          "failed to read patch file to end: {}",
          patch_file_path.display()
        )
      })?;

    patch_texts.insert(patch_file_path.display().to_string(), patch_text);
  }

  if patch_texts.is_empty() {
    tracing::info!("no patches found, skipping");
    return Ok(source.to_owned());
  }

  let mut current = String::from(source);
  let mut applied_count = 0;
  let config = ApplyConfig {
    fuzzy_config: FuzzyConfig {
      similarity_threshold: 1.0,
      ..Default::default()
    },
    ..Default::default()
  };
  for (patch_file_path, patch_text) in patch_texts.iter() {
    let patch = flickzeug::Patch::from_str(patch_text)
      .into_diagnostic()
      .with_context(|| format!("failed to parse patch: {patch_file_path}"))?;

    for (i, diff) in patch.iter().enumerate() {
      let (new, _stats) = flickzeug::apply_with_config(&current, diff, &config)
        .into_diagnostic()
        .with_context(|| {
          format!("failed to apply diff #{i} in patch: {patch_file_path}")
        })?;

      current = new;
      applied_count += 1;
    }
    tracing::info!(
      patch_file_path,
      "applied {n} diffs in patch file",
      n = patch.iter().count()
    );
  }

  tracing::info!(
    "applied all {diff_count} diffs from {patch_count} patch files",
    diff_count = applied_count,
    patch_count = patch_texts.len()
  );

  Ok(current)
}
