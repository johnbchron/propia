use std::{iter::FusedIterator, range::Range, slice};

use bytes::{Bytes, BytesMut};
use ipp_wire::{
  DecodeValueError, DecodedToken, DecodedTokenIdx, DecodedValue, DelimiterTag,
  Span, Spanned, ValueTag, decode_value,
};

use super::{AttrIdx, AttrRow, GroupRow, Inner, Message, ValueIdx, ValueRow};
use crate::Diagnostic;

/// The fields of an IPP [`Message`] header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
  /// The version, as `(major, minor)`.
  pub version:             (u8, u8),
  /// The operation of a request or the status of a response.
  pub operation_or_status: u16,
  /// The request ID.
  pub request_id:          u32,
}

impl Message {
  /// Returns the slice of tokens this message was produced from.
  #[must_use]
  pub fn tokens(&self) -> &[DecodedTokenIdx] {
    &self.0.tokens
  }

  /// Returns the header, unless the message was truncated before it finished.
  #[must_use]
  pub fn header(&self) -> Option<Header> {
    match self.0.tokens.first()? {
      DecodedToken::Header {
        version,
        operation_or_status,
        request_id,
        ..
      } => Some(Header {
        version:             (version.0.value, version.1.value),
        operation_or_status: operation_or_status.value,
        request_id:          request_id.value,
      }),
      _ => None,
    }
  }

  /// Determines whether the last token is an `end-of-attributes` tag.
  ///
  /// This is useful for preventing cases where job data attached after the fact
  /// would be incorrectly decoded as attribute data.
  #[must_use]
  pub fn is_terminated(&self) -> bool {
    matches!(
      self.tokens().last(),
      Some(DecodedToken::Delimiter {
        tag: Spanned {
          value: DelimiterTag::END_OF_ATTRIBUTES_TAG,
          ..
        },
      })
    )
  }

  /// Iterates through the attribute groups, in message order.
  pub fn groups(&self) -> impl ExactSizeIterator<Item = GroupRef<'_>> {
    let msg = &*self.0;
    msg.groups.iter().map(move |row| GroupRef { msg, row })
  }

  /// Iterates over the groups with a given tag. A response can hold several
  /// groups with the same tag, such as one job group per job.
  pub fn groups_tagged(
    &self,
    tag: DelimiterTag,
  ) -> impl Iterator<Item = GroupRef<'_>> {
    self.groups().filter(move |g| g.tag() == Some(tag))
  }

  /// Returns the problems found while structuring the message.
  #[must_use]
  pub fn diagnostics(&self) -> &[Diagnostic] {
    &self.0.diagnostics
  }

  /// Iterates over the bytes of the message as contiguous slices.
  #[allow(clippy::missing_panics_doc)]
  pub fn chunks(&self) -> impl Iterator<Item = &[u8]> {
    let msg = &*self.0;
    msg.all_spans().map(|s| msg.buffer.slice(s))
  }

  /// Copies the message into one contiguous buffer.
  #[must_use]
  pub fn to_bytes(&self) -> Bytes {
    let msg = &*self.0;
    let mut spans = msg.all_spans();

    match (spans.next(), spans.next()) {
      // empty buffer
      (None, _) => Bytes::new(),
      // only one segment
      (Some(span), None) => {
        // only one span means it doesn't cross segment borders
        msg.buffer.slice_bytes(span)
      }
      _ => {
        let mut out = BytesMut::with_capacity(self.encoded_len());
        self.chunks().for_each(|c| out.extend_from_slice(c));
        out.freeze()
      }
    }
  }

  /// Returns the total encoded length of the message.
  #[must_use]
  pub fn encoded_len(&self) -> usize {
    self.0.all_spans().map(|s| s.len() as usize).sum()
  }
}

/// An isolated [`DecodedTokenIdx::Value`](ipp_wire::DecodedTokenIdx::Value).
pub(crate) struct ValueToken {
  pub(crate) tag:   ValueTag,
  pub(crate) name:  Span,
  pub(crate) value: Span,
}

impl Inner {
  /// Extracts a [`ValueToken`] from the message token stream. Only call on
  /// `Value` tokens.
  pub(crate) fn value_token(&self, i: u32) -> ValueToken {
    match self.tokens[i as usize] {
      DecodedToken::Value {
        tag, name, value, ..
      } => ValueToken {
        tag:   tag.value,
        name:  name.span,
        value: value.span,
      },
      _ => panic!("value_token() was called on a token that was not a value"),
    }
  }

  fn attr(&self, index: AttrIdx) -> AttrRef<'_> {
    AttrRef {
      msg: self,
      row: &self.attrs[index.0 as usize],
    }
  }

  fn value(&self, index: ValueIdx) -> ValueRef<'_> {
    ValueRef {
      msg: self,
      row: &self.values[index.0 as usize],
    }
  }

  /// Iterates over the merged byte spans of all the message tokens.
  fn all_spans(&self) -> Spans<'_> {
    Spans {
      msg:     self,
      tokens:  self.tokens.iter(),
      pending: None,
    }
  }
}

/// An iterator over the byte spans of a token range, merging neighbours.
///
/// An edited message keeps its tokens in several segments, so a range of tokens
/// isn't one span of bytes.
pub struct Spans<'m> {
  msg:     &'m Inner,
  tokens:  slice::Iter<'m, DecodedTokenIdx>,
  pending: Option<Span>,
}

impl Iterator for Spans<'_> {
  type Item = Span;

  fn next(&mut self) -> Option<Span> {
    let mut current = self
      .pending
      .take()
      .or_else(|| self.tokens.next().map(DecodedToken::span))?;

    for token in self.tokens.by_ref() {
      let span = token.span();
      let adjacent = span.start == current.end
        && !self.msg.buffer.is_segment_start(span.start);
      if !adjacent {
        self.pending = Some(span);
        break;
      }
      current.end = span.end;
    }

    Some(current)
  }
}

impl FusedIterator for Spans<'_> {}

/// A view of an IPP Attribute Group.
#[derive(Clone, Copy)]
pub struct GroupRef<'m> {
  pub(crate) msg: &'m Inner,
  pub(crate) row: &'m GroupRow,
}

impl<'m> GroupRef<'m> {
  /// Returns the range of tokens this group covers.
  #[must_use]
  pub fn tokens(self) -> Range<u32> {
    self.row.tokens
  }

  /// Returns the group's tag. An implicit group, opened by an attribute with no
  /// preceding delimiter, has no tag.
  #[must_use]
  pub fn tag(self) -> Option<DelimiterTag> {
    match self.msg.tokens[self.row.tokens.start as usize] {
      DecodedToken::Delimiter { tag } => Some(tag.value),
      _ => None,
    }
  }

  /// Iterates through the group's attributes, in message order.
  pub fn attrs(self) -> impl ExactSizeIterator<Item = AttrRef<'m>> {
    let msg = self.msg;
    self.row.attrs.iter().map(move |&index| msg.attr(index))
  }

  /// Returns the first attribute in the group with the given name.
  pub fn get(self, name: impl AsRef<[u8]>) -> Option<AttrRef<'m>> {
    self.get_all(name).next()
  }

  /// Iterates through all the attributes in the group that have the given name.
  pub fn get_all(
    self,
    name: impl AsRef<[u8]>,
  ) -> impl Iterator<Item = AttrRef<'m>> {
    self.attrs().filter(move |a| a.name() == name.as_ref())
  }
}

/// A view of an IPP Attribute.
#[derive(Clone, Copy)]
pub struct AttrRef<'m> {
  pub(crate) msg: &'m Inner,
  pub(crate) row: &'m AttrRow,
}

impl<'m> AttrRef<'m> {
  /// Returns the range of tokens this attribute covers.
  #[must_use]
  pub fn tokens(self) -> Range<u32> {
    self.row.tokens
  }

  /// Returns the attribute's name.
  #[must_use]
  pub fn name(self) -> &'m [u8] {
    let token = self.msg.value_token(self.row.tokens.start);

    if !token.name.is_empty() {
      self.msg.buffer.slice(token.name)
    } else if token.tag == ValueTag::MEMBER_ATTR_NAME {
      self.msg.buffer.slice(token.value)
    } else {
      &[]
    }
  }

  /// Iterates through the attribute's values, in message order.
  pub fn values(self) -> impl ExactSizeIterator<Item = ValueRef<'m>> {
    let msg = self.msg;
    self.row.values.iter().map(move |&index| msg.value(index))
  }

  /// Returns the value at this position.
  #[must_use]
  pub fn value(self, index: usize) -> Option<ValueRef<'m>> {
    let index = *self.row.values.get(index)?;
    Some(self.msg.value(index))
  }
}

/// A view of an IPP Value.
#[derive(Clone, Copy)]
pub struct ValueRef<'m> {
  pub(crate) msg: &'m Inner,
  pub(crate) row: &'m ValueRow,
}

impl<'m> ValueRef<'m> {
  /// Returns the range of tokens this attribute covers.
  #[must_use]
  pub fn tokens(self) -> Range<u32> {
    self.row.tokens
  }

  /// Returns the value's tag.
  #[must_use]
  pub fn tag(self) -> ValueTag {
    self.msg.value_token(self.row.tokens.start).tag
  }

  /// Returns the raw value bytes, without any extension type prefix.
  #[must_use]
  pub fn bytes(self) -> &'m [u8] {
    let token = self.msg.value_token(self.row.tokens.start);
    self.msg.buffer.slice(token.value)
  }

  /// Indicates whether this value is a collection, which may be empty.
  #[must_use]
  pub fn is_collection(self) -> bool {
    self.tag() == ValueTag::BEG_COLLECTION
  }

  /// Iterates through a collection's members. This iterator is empty if not the
  /// value is not a collection.
  pub fn members(self) -> impl ExactSizeIterator<Item = AttrRef<'m>> {
    let msg = self.msg;
    self.row.members.iter().map(move |&index| msg.attr(index))
  }

  /// Returns the first member with this name, if this value is a collection.
  pub fn member(self, name: impl AsRef<[u8]>) -> Option<AttrRef<'m>> {
    self.members().find(|a| a.name() == name.as_ref())
  }

  /// Decodes a value's bytes based on its tag. Uses [`ipp_wire::decode_value`].
  pub fn decode(self) -> Result<DecodedValue<'m>, DecodeValueError> {
    decode_value(self.tag(), self.bytes())
  }
}
