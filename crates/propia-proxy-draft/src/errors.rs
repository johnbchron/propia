mod content_type;

use std::{error::Error, fmt};

use axum::response::IntoResponse;
use http::{HeaderMap, HeaderValue, StatusCode, header::CONTENT_TYPE};

pub use self::content_type::IppContentTypeError;

#[derive(Debug)]
pub enum ProxyError {
  ContentType(IppContentTypeError),
  ProxyEndpointMissing,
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
  pub fn message(&self) -> &'static str {
    match self {
      Self::ContentType(content_type_error) => content_type_error.message(),
      Self::ProxyEndpointMissing => {
        "the proxy endpoint is missing (internal error)"
      }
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

  pub fn status(&self) -> StatusCode {
    match self {
      Self::ContentType(content_type_error) => content_type_error.status(),
      Self::BadRequestHostHeader | Self::RequestHostInvalidEndpoint => {
        StatusCode::BAD_REQUEST
      }
      Self::InboundEditingFailed
      | Self::FailedBuildingUpstreamUrl
      | Self::InboundReplyEditingFailed
      | Self::ProxyEndpointMissing => StatusCode::INTERNAL_SERVER_ERROR,
      Self::FailedSendingToUpstream
      | Self::InboundStreamInterrupted
      | Self::InboundReplyStreamInterrupted => StatusCode::BAD_GATEWAY,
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
    let headers = HeaderMap::from_iter([(
      CONTENT_TYPE,
      HeaderValue::from_static("text/plain"),
    )]);

    (self.status(), headers, self.message()).into_response()
  }
}

impl Error for ProxyError {}
