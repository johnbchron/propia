mod load;
mod patch;

use clap::Parser;
use std::{path::PathBuf, sync::Arc};
use tracing::Level;
use tracing_subscriber::{
  EnvFilter, layer::SubscriberExt, util::SubscriberInitExt,
};

use miette::{Context, IntoDiagnostic, bail};

#[derive(Debug, Clone, Parser)]
struct Args {
  #[arg(short, long)]
  source_path: Option<PathBuf>,
  #[arg(short, long)]
  patch_dir_path: Option<PathBuf>,
}

const SOURCE_PATH_FROM_MANIFEST: &str =
  "../ipp-registry/data/ipp-registrations.xml";

const PATCH_DIR_PATH_FROM_MANIFEST: &str = "../ipp-registry/data/patches/";

impl Args {
  fn source_path(&self) -> miette::Result<PathBuf> {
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

  fn patch_dir_path(&self) -> miette::Result<PathBuf> {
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

fn main() -> miette::Result<()> {
  tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer())
    .with(
      EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy(),
    )
    .init();

  let args = Args::parse();

  let source =
    self::load::load_source(&args).context("failed to load source")?;

  let patched_source = self::patch::apply_patches_to_source(&args, &source)
    .context("failed to apply patches to source")?;
  let patched_source: Arc<str> = patched_source.into();

  let raw_records = self::load::load_records_from_source(patched_source)
    .context("failed to load raw records from source")?;

  Ok(())
}
