mod rewriting;

use clap::Parser;
use ipp_message_util::inbound::Inbound;
use std::io::{self};
use tracing::Level;
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

use axum::{
  Router,
  body::Body,
  debug_handler,
  extract::{Path, Request, State},
  response::IntoResponse,
  routing::post,
};
use futures::TryStreamExt;
use ipp_message::Limits;
use reqwest::{
  Client, StatusCode, Url,
  header::{CONTENT_LENGTH, CONTENT_TYPE, HOST},
};

use self::rewriting::{Endpoint, Rewriter};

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

#[debug_handler]
async fn proxy_handler(
  State(state): State<AppState>,
  path: Option<Path<String>>,
  req: Request,
) -> Result<impl IntoResponse, impl IntoResponse> {
  // make sure content-type is IPP
  match req.headers().get(CONTENT_TYPE) {
    Some(content_type)
      if matches!(content_type.to_str(), Ok(IPP_CONTENT_TYPE)) => {}
    Some(_) => {
      tracing::error!("unsupported content type");
      return Err((
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "Unsupported content type",
      ));
    }
    None => {
      tracing::error!("no content type specified");
      return Err((StatusCode::BAD_REQUEST, "No content type specified"));
    }
  }

  let req_host_header = req
    .headers()
    .get(HOST)
    .and_then(|h| h.to_str().ok())
    .unwrap_or_default();
  let proxy_endpoint = Endpoint::parse(b"ipp", req_host_header.as_bytes())
    .ok_or_else(|| {
      tracing::error!(
        "could not parse endpoint from request host header: {req_host_header:?}"
      );
      (StatusCode::BAD_REQUEST, "Malformed or missing host header")
    })?;

  let to_upstream_rewriter = Rewriter {
    from: vec![proxy_endpoint.clone()],
    to: state.upstream.clone(),
  };
  let to_client_rewriter = Rewriter {
    from: vec![state.upstream.clone()],
    to: proxy_endpoint,
  };

  let inbound_content_length = req
    .headers()
    .get(CONTENT_LENGTH)
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.parse::<u64>().ok());

  // form the inbound stream from the request body
  let inbound =
    Inbound::read(req.into_body().into_data_stream(), Limits::default()).await;

  // if the inbound stream is interrupted, fail the request
  let Ok(inbound) = inbound else {
    tracing::error!("inbound request terminated early");
    return Err((StatusCode::BAD_REQUEST, "Request terminated early"));
  };

  // assign content length
  let inbound = inbound.with_len(inbound_content_length);

  tracing::info!("got inbound message: {:?}", inbound.message());

  // split and edit if the message is propery terminated, otherwise just send
  let outbound = match inbound.split() {
    Ok(mut split) => {
      // edit the message with the rewriter
      split
        .edit(|m, e| to_upstream_rewriter.apply(m, e))
        .map_err(|_| {
          tracing::error!("inbound editing failed");
          (StatusCode::INTERNAL_SERVER_ERROR, "inbound editing failed")
        })?;

      // prep for outbound stream
      split.into_outbound()
    }
    Err(inbound) => {
      // pass along without editing
      tracing::error!("failed to split inbound message from document");
      inbound.into_verbatim()
    }
  };

  // set the upstream with the current path
  let (upstream_host, upstream_port) = state.upstream.host_and_port();
  let mut upstream_target = Url::parse(&format!(
    "http://{upstream_host}:{upstream_port}"
  ))
  .map_err(|_| {
    tracing::error!(upstream = ?state.upstream, "failed to build upstream URL");
    (
      StatusCode::INTERNAL_SERVER_ERROR,
      "failed to build upstream URL",
    )
  })?;
  upstream_target.set_path(path.as_ref().map(|p| &*p.0).unwrap_or("/"));

  let reply = state
    .client
    .post(upstream_target)
    .header(CONTENT_TYPE, IPP_CONTENT_TYPE)
    .body(reqwest::Body::wrap_stream(Box::pin(
      outbound.map_err(Box::new),
    )))
    .send()
    .await
    .map_err(|error| {
      tracing::error!(%error, "failed to send to upstream");
      (StatusCode::BAD_GATEWAY, "failed to send to upstream")
    })?;

  let reply_status = reply.status();
  let reply_body = reply.bytes_stream().map_err(io::Error::other);

  let reply_inbound = Inbound::read(reply_body, Limits::default()).await;

  let Ok(reply_inbound) = reply_inbound else {
    tracing::error!("reply from upstream terminated early");
    return Err((
      StatusCode::BAD_GATEWAY,
      "reply from upstream was interrupted",
    ));
  };

  tracing::info!("got reply message: {:?}", reply_inbound.message());

  // split and edit if the message is propery terminated, otherwise just send
  let reply_outbound = match reply_inbound.split() {
    Ok(mut split) => {
      // edit the message with the rewriter
      split
        .edit(|m, e| to_client_rewriter.apply(m, e))
        .map_err(|_| {
          tracing::error!("reply editing failed");
          (StatusCode::INTERNAL_SERVER_ERROR, "reply editing failed")
        })?;

      // prep for outbound stream
      split.into_outbound()
    }
    Err(reply_inbound) => {
      // pass along without editing
      tracing::error!("failed to split message from document");
      reply_inbound.into_verbatim()
    }
  };

  Ok((reply_status, Body::from_stream(reply_outbound)))
}

#[tokio::main]
async fn main() {
  tracing_subscriber::registry()
    .with(fmt::layer())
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
