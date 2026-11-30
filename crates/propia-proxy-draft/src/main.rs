mod body;
mod codec;
mod errors;
mod extractors;
mod forward;
mod proxy_handler;
mod rewrite;
mod rewriting;

use axum::{Router, routing::post};
use clap::Parser;
use reqwest::Client;
use tracing::Level;
use tracing_subscriber::{EnvFilter, prelude::*};

use self::{proxy_handler::proxy_handler, rewriting::Endpoint};

const IPP_CONTENT_TYPE: &str = "application/ipp";

#[derive(Parser, Clone, Debug)]
struct Args {
  /// The port that the proxy listens on.
  #[arg(short = 'p', long, default_value = "6311")]
  listen_port: u16,
  /// The upstream URL to forward requests to.
  #[arg(short, long)]
  upstream: String,
}

#[derive(Clone, Debug)]
struct AppState {
  client: Client,
  upstream: Endpoint,
}

#[tokio::main]
async fn main() {
  tracing_subscriber::registry()
    .with(tracing_subscriber::fmt::layer())
    .with(
      EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy(),
    )
    .init();

  let Args {
    listen_port,
    upstream,
  } = Args::parse();

  let upstream = self::rewriting::split_uri(upstream.as_bytes())
    .and_then(|(scheme, authority, _rest)| Endpoint::parse(scheme, authority))
    .expect("failed to parse upstream endpoint");

  let listen_addr = format!("0.0.0.0:{listen_port}");
  tracing::info!(
    "proxying traffic at {listen_addr} to: {}",
    upstream.prefix()
  );

  let app_state = AppState {
    client: Client::new(),
    upstream,
  };

  let router = Router::new()
    .route("/", post(proxy_handler))
    .route("/{*wildcard}", post(proxy_handler))
    .with_state(app_state);

  let listener = tokio::net::TcpListener::bind(listen_addr)
    .await
    .expect("failed to bind listener");

  axum::serve(listener, router)
    .await
    .expect("failed to serve")
}
