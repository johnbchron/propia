#![feature(lock_value_accessors)]

mod body;
mod capture;
mod codec;
mod errors;
mod forward;
mod rewrite;
mod rewriting;

use axum::{Router, routing::post_service};
use clap::Parser;
use ipp_message::Limits;
use reqwest::Client;
use tower::ServiceBuilder;
use tracing::Level;
use tracing_subscriber::{EnvFilter, prelude::*};

use self::{
  capture::{CaptureLayer, CaptureSink, CaptureStage},
  codec::IppCodecLayer,
  forward::Forward,
  rewrite::RewriteLayer,
  rewriting::Endpoint,
};

const IPP_CONTENT_TYPE: &str = "application/ipp";

#[derive(Parser, Clone, Debug)]
struct Args {
  /// The port that the proxy listens on.
  #[arg(short = 'p', long, default_value = "6311")]
  listen_port: u16,
  /// The upstream URL to forward requests to.
  #[arg(short, long)]
  upstream:    String,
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
    upstream: upstream_str,
  } = Args::parse();

  let upstream = self::rewriting::split_uri(upstream_str.as_bytes())
    .and_then(|(scheme, authority, _rest)| Endpoint::parse(scheme, authority))
    .expect("failed to parse upstream endpoint");

  let listen_addr = format!("0.0.0.0:{listen_port}");
  tracing::info!(
    "proxying traffic at {listen_addr} to: {}",
    upstream.prefix()
  );

  let sink = CaptureSink::new(1000);
  let limits = Limits::default();

  let ipp_service = ServiceBuilder::new()
    .layer(IppCodecLayer { limits })
    .layer(CaptureLayer::new(CaptureStage::Client, sink.clone()))
    .layer(RewriteLayer {
      upstream: upstream.clone(),
    })
    .layer(CaptureLayer::new(CaptureStage::Wire, sink.clone()))
    .service(Forward {
      client: Client::new(),
      upstream,
      limits,
    });

  let proxy_router = Router::new()
    .route("/", post_service(ipp_service.clone()))
    .route("/{*path}", post_service(ipp_service));

  let listener = tokio::net::TcpListener::bind(listen_addr)
    .await
    .expect("failed to bind listener");

  axum::serve(listener, proxy_router)
    .await
    .expect("failed to serve")
}
