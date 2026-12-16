mod patch;
mod read;
mod run_state;

use std::path::PathBuf;

use clap::Parser;
use color_eyre::{Result, eyre::Context};
use tracing::Level;
use tracing_subscriber::{
  EnvFilter, layer::SubscriberExt, util::SubscriberInitExt,
};

use self::run_state::RunState;

#[derive(Parser, Debug, Clone)]
struct Args {
  /// Path to the XML registrations source file.
  #[arg(long)]
  source_path:    Option<PathBuf>,
  /// Path to the directory containing patches.
  #[arg(long)]
  patch_dir_path: Option<PathBuf>,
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

  color_eyre::install()?;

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

  let patched_source = self::patch::patch_source(&run_state, source)
    .context("failed to patch source")?;

  Ok(())
}
