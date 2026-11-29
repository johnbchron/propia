use crate::IPP_CONTENT_TYPE;
use axum::{
  extract::FromRequestParts,
  http::{self, StatusCode, header::CONTENT_TYPE},
};

pub struct IppContentType;

impl<S: Sync> FromRequestParts<S> for IppContentType {
  type Rejection = (StatusCode, &'static str);

  async fn from_request_parts(
    parts: &mut http::request::Parts,
    _: &S,
  ) -> Result<Self, Self::Rejection> {
    match parts.headers.get(CONTENT_TYPE) {
      Some(content_type)
        if matches!(content_type.to_str(), Ok(IPP_CONTENT_TYPE)) =>
      {
        Ok(IppContentType)
      }
      Some(content_type) => {
        tracing::debug!(
          "unsupported content type specified for IPP-only endpoint: {}",
          content_type.to_str().unwrap_or("[not_utf8]")
        );
        Err((
          StatusCode::UNSUPPORTED_MEDIA_TYPE,
          "Unsupported content type",
        ))
      }
      None => {
        tracing::error!("no content type specified for IPP-only endpoint");
        Err((StatusCode::BAD_REQUEST, "No content type specified"))
      }
    }
  }
}
