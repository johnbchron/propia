use bytes::Bytes;
use futures::stream::BoxStream;
use ipp_message::{
  Limits, Message,
  edit::{Edit, EditError},
};
use ipp_message_util::{
  inbound::{Inbound, Interrupted, Split},
  outbound::Outbound,
};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub type ByteStream = BoxStream<'static, Result<Bytes, BoxError>>;

pub type IppRequest = http::Request<IppBody>;
pub type IppResponse = http::Response<IppBody>;

pub enum IppBody {
  /// A terminated message with following job data.
  Editable(Split<ByteStream>),
  /// An unterminated message and job data. This cannot be edited and is
  /// forwarded verbatim.
  Opaque(Inbound<ByteStream>),
}

impl IppBody {
  pub async fn read(
    stream: ByteStream,
    limits: Limits,
    len: Option<u64>,
  ) -> Result<Self, Interrupted<BoxError>> {
    let inbound = Inbound::read(stream, limits).await?.with_len(len);

    Ok(match inbound.split() {
      Ok(split) => Self::Editable(split),
      Err(inbound) => Self::Opaque(inbound),
    })
  }

  pub fn message(&self) -> &Message {
    match self {
      Self::Editable(s) => s.message(),
      Self::Opaque(i) => i.message(),
    }
  }

  pub fn is_editable(&self) -> bool {
    matches!(self, Self::Editable(_))
  }

  /// Edits the message if it's editable, skiping otherwise.
  pub fn edit<F>(&mut self, f: F) -> Result<(), EditError>
  where
    F: for<'m> FnOnce(&'m Message, &mut Edit<'m>),
  {
    match self {
      Self::Editable(s) => s.edit(f),
      Self::Opaque(_) => {
        tracing::warn!("message is unterminated; editing skipped");
        Ok(())
      }
    }
  }

  pub fn into_outbound(self) -> Outbound<ByteStream> {
    match self {
      Self::Editable(s) => s.into_outbound(),
      Self::Opaque(i) => i.into_verbatim(),
    }
  }
}
