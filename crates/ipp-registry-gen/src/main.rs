mod read;

use std::path::PathBuf;

use clap::Parser;
use color_eyre::{
  Result,
  eyre::{Context, eyre},
};
use tracing::Level;
use tracing_subscriber::{
  EnvFilter, layer::SubscriberExt, util::SubscriberInitExt,
};

#[derive(Parser, Debug, Clone)]
struct Args {
  /// Path to the XML registrations source file.
  #[arg(long)]
  source_path:    Option<PathBuf>,
  /// Path to the directory containing patches.
  #[arg(long)]
  patch_dir_path: Option<PathBuf>,
}

struct RunState {
  source_path:    PathBuf,
  patch_dir_path: PathBuf,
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
      })?;
    let patch_dir_path = args
      .patch_dir_path
      .or(
        cargo_manifest_dir
          .clone()
          .map(|md| md.join("../ipp-registry/data/patches")),
      )
      .ok_or_else(|| {
        eyre!("patch dir path wasn't set and CARGO_MANIFEST_DIR wasn't present")
      })?;

    Ok(RunState {
      source_path,
      patch_dir_path,
    })
  }
}

fn main() -> Result<()> {
  tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer().without_time())
    .with(
      EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy(),
    )
    .init();

  let args = Args::parse();
  tracing::debug!(?args, "parsed command-line args");

  let run_state =
    RunState::try_from(args).context("failed to build run state from args")?;

  let source =
    self::read::read_source(&run_state).context("failed to read source")?;
  tracing::info!(
    source_len = source.as_ref().len(),
    "read registration source"
  );

  Ok(())
}
