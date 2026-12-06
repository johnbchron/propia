use std::path::PathBuf;

use clap::Parser;
use miette::{Context, IntoDiagnostic, bail};

#[derive(Debug, Clone, Parser)]
pub struct Args {
  #[arg(short, long)]
  source_path:    Option<PathBuf>,
  #[arg(short, long)]
  patch_dir_path: Option<PathBuf>,
}

const SOURCE_PATH_FROM_MANIFEST: &str =
  "../ipp-registry/data/ipp-registrations.xml";

const PATCH_DIR_PATH_FROM_MANIFEST: &str = "../ipp-registry/data/patches/";

impl Args {
  pub fn source_path(&self) -> miette::Result<PathBuf> {
    let source_path = match &self.source_path {
      Some(source_path) => source_path.clone(),
      None => {
        let Some(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR").ok()
        else {
          bail!(
            help = "set either the source path argument or the \
                    CARGO_MANIFEST_DIR variable",
            "no source file path set"
          );
        };
        PathBuf::from(manifest_dir).join(SOURCE_PATH_FROM_MANIFEST)
      }
    };
    let source_path = source_path
      .canonicalize()
      .into_diagnostic()
      .context("failed to canonicalize source path")?;

    Ok(source_path)
  }

  pub fn patch_dir_path(&self) -> miette::Result<PathBuf> {
    let patch_dir_path = match &self.patch_dir_path {
      Some(patch_dir_path) => patch_dir_path.clone(),
      None => {
        let Some(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR").ok()
        else {
          bail!(
            help = "set either the source path argument or the \
                    CARGO_MANIFEST_DIR variable",
            "no patch directory path set"
          );
        };
        PathBuf::from(manifest_dir).join(PATCH_DIR_PATH_FROM_MANIFEST)
      }
    };
    let patch_dir_path = patch_dir_path
      .canonicalize()
      .into_diagnostic()
      .context("failed to canonicalize patch directory path")?;

    Ok(patch_dir_path)
  }
}
