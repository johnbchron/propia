use std::{error::Error, fmt};

use axum::response::IntoResponse;
use http::{HeaderMap, HeaderValue, StatusCode, header::CONTENT_TYPE};

#[derive(Debug)]
pub enum IppContentTypeError {
  Missing,
  NonIpp,
}

impl fmt::Display for IppContentTypeError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.message())
  }
}

impl Error for IppContentTypeError {}

impl IppContentTypeError {
  fn message(&self) -> &'static str {
    match self {
      IppContentTypeError::Missing => {
        "the request did not include a Content-Type header"
      }
      IppContentTypeError::NonIpp => {
        "the Content-Type of the request was not `application/ipp`"
      }
    }
  }
}

impl IntoResponse for IppContentTypeError {
  fn into_response(self) -> axum::response::Response {
    let status = match self {
      IppContentTypeError::Missing => StatusCode::BAD_REQUEST,
      IppContentTypeError::NonIpp => StatusCode::UNSUPPORTED_MEDIA_TYPE,
    };

    let headers = HeaderMap::from_iter([(
      CONTENT_TYPE,
      HeaderValue::from_static("text/plain"),
    )]);

    (status, headers, self.message()).into_response()
  }
}
