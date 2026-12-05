mod load;
mod patch;

use clap::Parser;
use std::{path::PathBuf, sync::Arc};
use tracing::Level;
use tracing_subscriber::{
  EnvFilter, layer::SubscriberExt, util::SubscriberInitExt,
};

use miette::Context;

#[derive(Debug, Clone, Parser)]
struct Args {
  #[arg(short, long)]
  source_path: Option<PathBuf>,
  #[arg(short, long)]
  patch_dir_path: Option<PathBuf>,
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
