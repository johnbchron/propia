use std::{
  convert::Infallible,
  sync::atomic::{AtomicU64, Ordering},
  task::Poll,
};

use axum::{
  body::Body,
  response::{IntoResponse, Response},
};
use futures::{StreamExt, TryStreamExt, future::BoxFuture};
use http::{
  HeaderMap, HeaderValue, Request,
  header::{CONTENT_LENGTH, CONTENT_TYPE, HOST},
};
use ipp_message::Limits;
use tower::{Layer, Service, ServiceExt};
use tracing::Instrument;

use crate::{
  IPP_CONTENT_TYPE,
  body::{ByteStream, IppBody, IppRequest, IppResponse},
  errors::{IppContentTypeError, ProxyError},
  rewriting::Endpoint,
};

/// An endpoint that represents the proxy.
#[derive(Clone, Debug)]
pub struct ProxyEndpoint(pub Endpoint);

/// An ID that identifies a message exchange through the proxy.
#[derive(Clone, Copy, Debug)]
pub struct ExchangeId(pub u64);

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct IppCodecLayer {
  pub limits: Limits,
}

impl<S> Layer<S> for IppCodecLayer {
  type Service = IppCodec<S>;

  fn layer(&self, inner: S) -> IppCodec<S> {
    IppCodec {
      inner,
      limits: self.limits,
    }
  }
}

#[derive(Clone, Debug)]
pub struct IppCodec<S> {
  inner:  S,
  limits: Limits,
}

impl<S> Service<Request<Body>> for IppCodec<S>
where
  S: Service<IppRequest, Response = IppResponse, Error = ProxyError>
    + Clone
    + Send
    + 'static,
  S::Future: Send,
{
  type Error = Infallible;
  type Future = BoxFuture<'static, Result<Response, Infallible>>;
  type Response = Response;

  fn poll_ready(
    &mut self,
    _: &mut std::task::Context<'_>,
  ) -> std::task::Poll<Result<(), Self::Error>> {
    Poll::Ready(Ok(()))
  }

  fn call(&mut self, req: Request<Body>) -> Self::Future {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let span = tracing::info_span!(
      "exchange",
      id,
      path = %req.uri().path(),
      ipp_request_id = tracing::field::Empty
    );

    let inner = self.inner.clone();
    let limits = self.limits;

    Box::pin(
      async move {
        Ok(match handle(inner, limits, id, req).await {
          Ok(res) => res,
          Err(e) => {
            tracing::error!("{e}");
            e.into_response()
          }
        })
      }
      .instrument(span),
    )
  }
}

async fn handle<S>(
  inner: S,
  limits: Limits,
  id: u64,
  req: Request<Body>,
) -> Result<Response, ProxyError>
where
  S: Service<IppRequest, Response = IppResponse, Error = ProxyError>,
{
  // check the request content type
  match req.headers().get(CONTENT_TYPE) {
    Some(content_type)
      if matches!(content_type.to_str(), Ok(IPP_CONTENT_TYPE)) => {}
    Some(content_type) => {
      tracing::debug!(
        "unsupported content type specified for IPP-only endpoint: {}",
        content_type.to_str().unwrap_or("[not_utf8]")
      );
      return Err(ProxyError::ContentType(IppContentTypeError::NonIpp));
    }
    None => {
      tracing::error!("no content type specified for IPP-only endpoint");
      return Err(ProxyError::ContentType(IppContentTypeError::Missing));
    }
  }

  let endpoint = host_endpoint_from_headers(req.headers())?;
  let len = content_length_from_headers(req.headers());

  let (mut parts, body) = req.into_parts();

  // build an IPP body
  let stream: ByteStream = body.into_data_stream().map_err(Into::into).boxed();
  let body = IppBody::read(stream, limits, len)
    .await
    .map_err(|_| ProxyError::InboundStreamInterrupted)?;

  // record the message ID in the span
  if let Some(h) = body.message().header() {
    tracing::Span::current().record("ipp_request_id", h.request_id);
  }

  // piggyback this data for downstream consumers
  parts.extensions.insert(ProxyEndpoint(endpoint));
  parts.extensions.insert(ExchangeId(id));

  // fire the inner service
  let res = inner.oneshot(Request::from_parts(parts, body)).await?;

  let (parts, body) = res.into_parts();
  let outbound = body.into_outbound();
  let headers = ipp_headers(outbound.remaining());

  Ok((parts.status, headers, Body::from_stream(outbound)).into_response())
}

fn host_endpoint_from_headers(
  headers: &HeaderMap,
) -> Result<Endpoint, ProxyError> {
  let host_header = headers
    .get(HOST)
    .and_then(|h| h.to_str().ok())
    .ok_or(ProxyError::BadRequestHostHeader)?;

  let endpoint = Endpoint::parse(b"ipp", host_header.as_bytes())
    .ok_or(ProxyError::RequestHostInvalidEndpoint)
    .inspect_err(|_| {
      tracing::error!(
        "could not parse endpoint from host header: {host_header:?}"
      );
    })?;

  Ok(endpoint)
}

fn content_length_from_headers(headers: &HeaderMap) -> Option<u64> {
  headers
    .get(CONTENT_LENGTH)
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.parse::<u64>().ok())
}

pub(crate) fn ipp_headers(content_len: Option<u64>) -> HeaderMap {
  let mut headers = HeaderMap::from_iter([(
    CONTENT_TYPE,
    HeaderValue::from_static(IPP_CONTENT_TYPE),
  )]);

  if let Some(content_len) = content_len {
    headers.insert(CONTENT_LENGTH, HeaderValue::from(content_len));
  }

  headers
}
