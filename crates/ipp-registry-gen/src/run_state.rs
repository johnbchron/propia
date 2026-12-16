use std::path::PathBuf;

use color_eyre::eyre::{Context, eyre};

use crate::Args;

pub struct RunState {
  pub source_path:    PathBuf,
  pub patch_dir_path: PathBuf,
}

impl TryFrom<Args> for RunState {
  type Error = color_eyre::Report;

  fn try_from(args: Args) -> Result<Self, Self::Error> {
    let cargo_manifest_dir =
      std::env::var("CARGO_MANIFEST_DIR").ok().map(PathBuf::from);

    let source_path = args
      .source_path
      .or(
        cargo_manifest_dir
          .clone()
          .map(|md| md.join("../ipp-registry/data/ipp-registrations.xml")),
      )
      .ok_or_else(|| {
        eyre!("source path wasn't set and CARGO_MANIFEST_DIR wasn't present")
      })?
      .canonicalize()
      .context("failed to canonicalize source path")?;

    let patch_dir_path = args
      .patch_dir_path
      .or(
        cargo_manifest_dir
          .clone()
          .map(|md| md.join("../ipp-registry/data/patches")),
      )
      .ok_or_else(|| {
        eyre!("patch dir path wasn't set and CARGO_MANIFEST_DIR wasn't present")
      })?
      .canonicalize()
      .context("failed to canonicalize patch dir path")?;

    Ok(RunState {
      source_path,
      patch_dir_path,
    })
  }
}
