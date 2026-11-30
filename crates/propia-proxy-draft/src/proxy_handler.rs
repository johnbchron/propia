use super::{AppState, IPP_CONTENT_TYPE};
use crate::{
  extractors::IppContentType,
  rewriting::{Endpoint, Rewriter},
};
use axum::{
  body::Body,
  debug_handler,
  extract::{Path, Request, State},
  http::{HeaderMap, HeaderValue},
  response::IntoResponse,
};
use futures::TryStreamExt;
use ipp_message::Limits;
use ipp_message_util::inbound::Inbound;
use reqwest::{
  StatusCode, Url,
  header::{CONTENT_LENGTH, CONTENT_TYPE, HOST},
};
use std::{error::Error, fmt, io};

#[derive(Debug)]
pub(crate) enum ProxyError {
  BadRequestHostHeader,
  RequestHostInvalidEndpoint,
  InboundStreamInterrupted,
  InboundEditingFailed,
  FailedBuildingUpstreamUrl,
  FailedSendingToUpstream,
  InboundReplyStreamInterrupted,
  InboundReplyEditingFailed,
}

impl ProxyError {
  pub(crate) fn message(&self) -> &'static str {
    match self {
      Self::BadRequestHostHeader => "missing host header from request",
      Self::RequestHostInvalidEndpoint => {
        "could not parse host as a valid IPP endpoint"
      }
      Self::InboundStreamInterrupted => {
        "the inbound stream was interrupted before finishing"
      }
      Self::InboundEditingFailed => "inbound message editing failed",
      Self::FailedBuildingUpstreamUrl => "failed to build upstream target URL",
      Self::FailedSendingToUpstream => "failed to send to upstream",
      Self::InboundReplyStreamInterrupted => {
        "the inbound reply stream was interrupted before finishing"
      }
      Self::InboundReplyEditingFailed => "inbound reply message editing failed",
    }
  }
}

impl fmt::Display for ProxyError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.message())
  }
}

impl IntoResponse for ProxyError {
  fn into_response(self) -> axum::response::Response {
    let status = match self {
      Self::BadRequestHostHeader
      | Self::RequestHostInvalidEndpoint
      | Self::InboundStreamInterrupted
      | Self::InboundReplyStreamInterrupted => StatusCode::BAD_REQUEST,
      Self::InboundEditingFailed
      | Self::FailedBuildingUpstreamUrl
      | Self::InboundReplyEditingFailed => StatusCode::INTERNAL_SERVER_ERROR,
      Self::FailedSendingToUpstream => StatusCode::BAD_GATEWAY,
    };

    (status, self.message()).into_response()
  }
}

impl Error for ProxyError {}

#[debug_handler]
#[tracing::instrument(skip_all, fields(ipp_request_id))]
pub(crate) async fn proxy_handler(
  State(state): State<AppState>,
  path: Option<Path<String>>,
  _ipp_content_type: IppContentType,
  req: Request,
) -> Result<impl IntoResponse, ProxyError> {
  let req_host_header = req
    .headers()
    .get(HOST)
    .and_then(|h| h.to_str().ok())
    .ok_or(ProxyError::BadRequestHostHeader)?;

  let proxy_endpoint = Endpoint::parse(b"ipp", req_host_header.as_bytes())
    .ok_or(ProxyError::RequestHostInvalidEndpoint)
    .inspect_err(|_| {
      tracing::error!(
        "could not parse endpoint from request host header: {req_host_header:?}"
      );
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
    Inbound::read(req.into_body().into_data_stream(), Limits::default())
      .await
      .inspect_err(|e| {
        tracing::error!("inbound request terminated early: {}", e.error);
      })
      .map_err(|_| ProxyError::InboundStreamInterrupted)?;

  // populate the request ID in the span
  if let Some(req_id) = inbound.message().header().map(|h| h.request_id) {
    tracing::Span::current().record("ipp_request_id", req_id);
  }

  // assign content length
  let inbound = inbound.with_len(inbound_content_length);

  tracing::info!("got inbound message: {:?}", inbound.message());

  // split and edit if the message is propery terminated, otherwise just send
  let outbound = match inbound.split() {
    Ok(mut split) => {
      // edit the message with the rewriter
      split
        .edit(|m, e| to_upstream_rewriter.apply(m, e))
        .inspect_err(|e| {
          tracing::error!("inbound editing failed: {e}");
        })
        .map_err(|_| ProxyError::InboundEditingFailed)?;

      // prep for outbound stream
      split.into_outbound()
    }
    Err(inbound) => {
      // pass along without editing
      tracing::error!(
        "failed to split inbound message from document, editing skipped"
      );
      inbound.into_verbatim()
    }
  };

  // set the upstream with the current path
  let (upstream_host, upstream_port) = state.upstream.host_and_port();
  let mut upstream_target = Url::parse(&format!(
    "http://{upstream_host}:{upstream_port}"
  ))
  .inspect_err(|e| {
    tracing::error!(upstream = ?state.upstream, "failed to build upstream URL: {e}");
  })
  .map_err(|_| ProxyError::FailedBuildingUpstreamUrl)?;
  upstream_target.set_path(path.as_ref().map(|p| &*p.0).unwrap_or("/"));

  let mut reply_headers = HeaderMap::from_iter([(
    CONTENT_TYPE,
    HeaderValue::from_static(IPP_CONTENT_TYPE),
  )]);
  if let Some(reply_content_length) = outbound.remaining() {
    reply_headers
      .insert(CONTENT_LENGTH, HeaderValue::from(reply_content_length));
  }

  let reply = state
    .client
    .post(upstream_target)
    .headers(reply_headers)
    .body(reqwest::Body::wrap_stream(Box::pin(
      outbound.map_err(Box::new),
    )))
    .send()
    .await
    .inspect_err(|e| {
      tracing::error!("failed to send to upstream: {e}");
    })
    .map_err(|_| ProxyError::FailedSendingToUpstream)?;

  let reply_status = reply.status();
  let reply_body = reply.bytes_stream().map_err(io::Error::other);

  let reply_inbound = Inbound::read(reply_body, Limits::default())
    .await
    .inspect_err(|e| {
      tracing::error!("reply from upstream terminated early: {}", e.error);
    })
    .map_err(|_| ProxyError::InboundReplyStreamInterrupted)?;

  tracing::info!("got reply message: {:?}", reply_inbound.message());

  // split and edit if the message is propery terminated, otherwise just send
  let reply_outbound = match reply_inbound.split() {
    Ok(mut split) => {
      // edit the message with the rewriter
      split
        .edit(|m, e| to_client_rewriter.apply(m, e))
        .inspect_err(|e| {
          tracing::error!("reply editing failed: {e}");
        })
        .map_err(|_| ProxyError::InboundReplyEditingFailed)?;

      // prep for outbound stream
      split.into_outbound()
    }
    Err(reply_inbound) => {
      // pass along without editing
      tracing::error!("failed to split message from document");
      reply_inbound.into_verbatim()
    }
  };

  let mut reply_outbound_headers = HeaderMap::from_iter([(
    CONTENT_TYPE,
    HeaderValue::from_static(IPP_CONTENT_TYPE),
  )]);
  if let Some(reply_outbound_content_len) = reply_outbound.remaining() {
    reply_outbound_headers.insert(
      CONTENT_LENGTH,
      HeaderValue::from(reply_outbound_content_len),
    );
  }

  Ok((
    reply_status,
    reply_outbound_headers,
    Body::from_stream(reply_outbound),
  ))
}
