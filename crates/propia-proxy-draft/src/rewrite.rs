use std::task::{Context, Poll};

use futures::future::BoxFuture;
use tower::{Layer, Service};

use crate::{
  body::{IppRequest, IppResponse},
  codec::ProxyEndpoint,
  errors::ProxyError,
  rewriting::{Endpoint, Rewriter},
};

#[derive(Clone)]
pub struct RewriteLayer {
  pub upstream: Endpoint,
}

impl<S> Layer<S> for RewriteLayer {
  type Service = Rewrite<S>;

  fn layer(&self, inner: S) -> Rewrite<S> {
    Rewrite {
      inner,
      upstream: self.upstream.clone(),
    }
  }
}

#[derive(Clone)]
pub struct Rewrite<S> {
  inner:    S,
  upstream: Endpoint,
}

impl<S> Service<IppRequest> for Rewrite<S>
where
  S: Service<IppRequest, Response = IppResponse, Error = ProxyError>
    + Clone
    + Send
    + 'static,
  S::Future: Send,
{
  type Error = ProxyError;
  type Future = BoxFuture<'static, Result<IppResponse, ProxyError>>;
  type Response = IppResponse;

  fn poll_ready(
    &mut self,
    cx: &mut Context<'_>,
  ) -> Poll<Result<(), ProxyError>> {
    self.inner.poll_ready(cx)
  }

  fn call(&mut self, mut req: IppRequest) -> Self::Future {
    // make sure we use the instance that actually returned ready
    let clone = self.inner.clone();
    let mut inner = std::mem::replace(&mut self.inner, clone);
    let upstream = self.upstream.clone();

    Box::pin(async move {
      let ProxyEndpoint(proxy) = req
        .extensions()
        .get::<ProxyEndpoint>()
        .cloned()
        .ok_or(ProxyError::ProxyEndpointMissing)?;

      let to_upstream = Rewriter {
        from: vec![proxy.clone()],
        to:   upstream.clone(),
      };
      let to_client = Rewriter {
        from: vec![upstream],
        to:   proxy,
      };

      req
        .body_mut()
        .edit(|m, e| to_upstream.apply(m, e))
        .map_err(|_| ProxyError::InboundEditingFailed)?;
      let mut res = inner.call(req).await?;
      res
        .body_mut()
        .edit(|m, e| to_client.apply(m, e))
        .map_err(|_| ProxyError::InboundReplyEditingFailed)?;

      Ok(res)
    })
  }
}
