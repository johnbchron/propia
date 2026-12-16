use std::{
  collections::BTreeMap,
  fs,
  io::{BufReader, Read},
  sync::Arc,
};

use color_eyre::{
  Result, Section, SectionExt,
  eyre::{Context, ContextCompat},
};
use flickzeug::Patch;
use tracing::instrument;

use crate::{read::Source, run_state::RunState};

pub struct PatchedSource {
  patched:  Arc<str>,
  original: Source,
  patches:  Arc<BTreeMap<String, String>>,
}

pub fn patch_source(state: &RunState, source: Source) -> Result<PatchedSource> {
  let patches = load_patches(state).context("failed to load patches")?;

  let mut current = source.as_ref().to_string();

  for (patch_name, patch_text) in patches.iter() {
    let patch = Patch::from_str(patch_text)
      .context("failed to parse patch")
      .with_section(|| patch_name.to_string().header("Patch Filename"))?;

    for diff in &patch {
      let (new, _stats) = flickzeug::apply(&current, diff)
        .context("failed to apply diff to source")
        .with_section(|| patch_name.to_string().header("Patch Filename"))
        .with_section(|| diff.to_string().header("Diff Contents"))?;
      current = new;
    }

    tracing::info!(
      "applied {count} diff{s} from `{patch_name}`",
      count = patch.len(),
      s = if patch.len() == 1 { "" } else { "s" }
    );
  }

  tracing::info!(
    "applied diffs from {count} patch{s}",
    count = patches.len(),
    s = if patches.len() == 1 { "" } else { "es" }
  );

  Ok(PatchedSource {
    patched:  current.into(),
    original: source,
    patches:  Arc::new(patches),
  })
}

#[instrument(
  skip_all,
  fields(
    patch_dir_path = state.patch_dir_path.display().to_string()
  )
)]
fn load_patches(state: &RunState) -> Result<BTreeMap<String, String>> {
  let mut map = BTreeMap::new();

  for entry_res in
    fs::read_dir(&state.patch_dir_path).context("failed to read patch dir")?
  {
    let dir_entry = entry_res.context("failed to read patch dir entry")?;

    let file_type = dir_entry
      .file_type()
      .context("failed to determine patch dir entry file type")?;

    if !file_type.is_file() {
      continue;
    }

    let path = dir_entry.path();

    let file_name = path
      .file_name()
      .context("failed to get file name of patch file")
      .with_section(|| path.display().to_string().header("Path"))?
      .to_str()
      .context("file name of patch file was not utf-8")?;

    if !path.extension().is_some_and(|e| e == "patch") {
      tracing::warn!("file in patch dir does not end in `.patch`, skipping");
      continue;
    }

    let file = fs::File::open(&path)
      .context("failed to open patch file")
      .with_section(|| file_name.to_string().header("File Name"))?;

    let mut contents = String::new();
    let mut reader = BufReader::new(file);
    reader
      .read_to_string(&mut contents)
      .context("failed to read contents of patch file")
      .with_section(|| file_name.to_string().header("File Name"))?;

    map.insert(file_name.into(), contents);
  }

  Ok(map)
}
