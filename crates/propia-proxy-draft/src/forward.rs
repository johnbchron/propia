use std::task::{Context, Poll};

use futures::{StreamExt, TryStreamExt, future::BoxFuture};
use ipp_message::Limits;
use tower::Service;

use crate::{
  body::{ByteStream, IppBody, IppRequest, IppResponse},
  codec::ipp_headers,
  errors::ProxyError,
  rewriting::Endpoint,
};

#[derive(Clone)]
pub struct Forward {
  pub client:   reqwest::Client,
  pub upstream: Endpoint,
  pub limits:   Limits,
}

impl Service<IppRequest> for Forward {
  type Error = ProxyError;
  type Future = BoxFuture<'static, Result<IppResponse, ProxyError>>;
  type Response = IppResponse;

  fn poll_ready(
    &mut self,
    _: &mut Context<'_>,
  ) -> Poll<Result<(), ProxyError>> {
    Poll::Ready(Ok(()))
  }

  fn call(&mut self, req: IppRequest) -> Self::Future {
    // no readiness check because Forward is always ready
    let this = self.clone();

    Box::pin(async move {
      let (parts, body) = req.into_parts();

      // build URL
      let (host, port) = this.upstream.host_and_port();
      let mut url = reqwest::Url::parse(&format!("http://{host}:{port}"))
        .map_err(|_| ProxyError::FailedBuildingUpstreamUrl)?;
      url.set_path(parts.uri.path());

      let outbound = body.into_outbound();
      let reply = this
        .client
        .post(url)
        .headers(ipp_headers(outbound.remaining()))
        .body(reqwest::Body::wrap_stream(outbound))
        .send()
        .await
        .map_err(|_| ProxyError::FailedSendingToUpstream)?;

      let status = reply.status();
      let len = reply.content_length();
      let stream: ByteStream = reply.bytes_stream().map_err(Into::into).boxed();
      let body = IppBody::read(stream, this.limits, len)
        .await
        .map_err(|_| ProxyError::InboundReplyStreamInterrupted)?;

      let mut res = IppResponse::new(body);
      *res.status_mut() = status;

      Ok(res)
    })
  }
}
