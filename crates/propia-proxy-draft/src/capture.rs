use std::{
  collections::VecDeque,
  sync::{Arc, Mutex},
  task::{Context, Poll},
  time::{Instant, SystemTime},
};

use futures::future::BoxFuture;
use ipp_message::Message;
use tokio::sync::broadcast;
use tower::{Layer, Service};

use crate::{
  body::{IppRequest, IppResponse},
  codec::ExchangeId,
  errors::ProxyError,
};

#[derive(Clone, Copy, Debug)]
pub enum CaptureStage {
  Client,
  Wire,
}

#[expect(dead_code)]
#[derive(Clone, Debug)]
pub struct Exchange {
  pub id:               Option<u64>,
  pub stage:            CaptureStage,
  pub at:               std::time::SystemTime,
  /// time to message decoding
  pub elapsed:          std::time::Duration,
  pub path:             String,
  pub request:          Message,
  pub request_editable: bool,
  pub response:         Result<(axum::http::StatusCode, Message), String>,
}

#[derive(Clone)]
pub struct CaptureSink {
  tx:       broadcast::Sender<Arc<Exchange>>,
  recent:   Arc<Mutex<VecDeque<Arc<Exchange>>>>,
  capacity: usize,
}

#[expect(dead_code)]
impl CaptureSink {
  pub fn new(capacity: usize) -> Self {
    let (tx, _) = broadcast::channel(256);
    Self {
      tx,
      recent: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
      capacity,
    }
  }

  pub fn subscribe(&self) -> broadcast::Receiver<Arc<Exchange>> {
    self.tx.subscribe()
  }

  pub fn recent(&self) -> Vec<Arc<Exchange>> {
    self
      .recent
      .get_cloned()
      .expect("capture lock poisoned")
      .into()
  }

  fn record(&self, ex: Exchange) {
    let ex = Arc::new(ex);

    {
      let mut recents = self.recent.lock().expect("capture lock poisoned");

      if recents.len() == self.capacity {
        recents.pop_front();
      }

      recents.push_back(ex.clone());
    }

    let _ = self.tx.send(ex);
  }
}

#[derive(Clone)]
pub struct CaptureLayer {
  stage: CaptureStage,
  sink:  CaptureSink,
}

impl CaptureLayer {
  pub fn new(stage: CaptureStage, sink: CaptureSink) -> Self {
    Self { stage, sink }
  }
}

impl<S> Layer<S> for CaptureLayer {
  type Service = Capture<S>;

  fn layer(&self, inner: S) -> Capture<S> {
    Capture {
      inner,
      stage: self.stage,
      sink: self.sink.clone(),
    }
  }
}

#[derive(Clone)]
pub struct Capture<S> {
  inner: S,
  stage: CaptureStage,
  sink:  CaptureSink,
}

impl<S> Service<IppRequest> for Capture<S>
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

  fn call(&mut self, req: IppRequest) -> Self::Future {
    // make sure we use the instance that actually returned ready
    let clone = self.inner.clone();
    let mut inner = std::mem::replace(&mut self.inner, clone);
    let (sink, stage) = (self.sink.clone(), self.stage);

    let id = req.extensions().get::<ExchangeId>().map(|i| i.0);
    let path = req.uri().path().to_owned();
    let request = req.body().message().clone();
    let request_editable = req.body().is_editable();
    let (at, start) = (SystemTime::now(), Instant::now());

    Box::pin(async move {
      let result = inner.call(req).await;

      let response = match &result {
        Ok(res) => Ok((res.status(), res.body().message().clone())),
        Err(e) => Err(e.to_string()),
      };

      sink.record(Exchange {
        id,
        stage,
        at,
        elapsed: start.elapsed(),
        path,
        request,
        request_editable,
        response,
      });

      result
    })
  }
}
