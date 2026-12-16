use clap::Parser;
use tracing::Level;
use tracing_subscriber::{
  EnvFilter, layer::SubscriberExt, util::SubscriberInitExt,
};

#[derive(Parser, Debug, Clone)]
struct Args {}

fn main() {
  tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer().without_time())
    .with(
      EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy(),
    )
    .init();

  let args = Args::parse();
  tracing::debug!(?args, "parsed command-line args")
}
