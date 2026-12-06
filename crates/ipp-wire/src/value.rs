use std::{error::Error, fmt};

use crate::ValueTag;

/// An attribute value field, interpreted according to its [`ValueTag`].
///
/// Produced by [`decode_value`]. Variable-length data borrows from the input.
/// Character-string syntaxes are returned as raw bytes, because the charset of
/// `text` and `name` values depends on the message's `attributes-charset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodedValue<'a> {
  /// An `out-of-band` value (in the range `0x10..=0x1F`), such as `unsupported`
  /// , `unknown`, or `no-value`. There is no additional data.
  OutOfBand {
    /// The tag byte.
    tag: u8,
  },
  /// An `integer` value (`0x21`).
  Integer(i32),
  /// A `boolean` value (`0x22`).
  Boolean(bool),
  /// An `enum` value (`0x23`).
  Enum(i32),
  /// An `octetString` value with an unspecified format (`0x30`).
  OctetString(&'a [u8]),
  /// A `dateTime` value (`0x31`).
  DateTime(DateTime),
  /// A `resolution` value (`0x32`).
  Resolution(Resolution),
  /// A `rangeOfInteger` value (`0x33`).
  RangeOfInteger {
    /// The lower bound, inclusive.
    lower: i32,
    /// The upper bound, inclusive.
    upper: i32,
  },
  /// A `begCollection` value tag (`0x34`), opening a collection value.
  BegCollection,
  /// A `textWithLanguage` value (`0x35`).
  TextWithLanguage {
    /// The `naturalLanguage` of the text.
    language: &'a [u8],
    /// The text.
    text:     &'a [u8],
  },
  /// A `nameWithLanguage` value (`0x36`).
  NameWithLanguage {
    /// The `naturalLanguage` of the name.
    language: &'a [u8],
    /// The name.
    name:     &'a [u8],
  },
  /// An `endCollection` (`0x37`), closing a collection value.
  EndCollection,
  /// A `textWithoutLanguage` value (`0x41`).
  TextWithoutLanguage(&'a [u8]),
  /// A `nameWithoutLanguage` value (`0x42`).
  NameWithoutLanguage(&'a [u8]),
  /// A `keyword` value (`0x44`).
  Keyword(&'a [u8]),
  /// A `uri` value (`0x45`).
  Uri(&'a [u8]),
  /// A `uriScheme` value (`0x46`).
  UriScheme(&'a [u8]),
  /// A `charset` value (`0x47`).
  Charset(&'a [u8]),
  /// A `naturalLanguage` value (`0x48`).
  NaturalLanguage(&'a [u8]),
  /// A `mimeMediaType` value (`0x49`).
  MimeMediaType(&'a [u8]),
  /// A `memberAttrName` value (`0x4A`), naming a collection member.
  MemberAttrName(&'a [u8]),
  /// A standard tag that RFC 8010 assigns no syntax to. The value is opaque.
  Unassigned {
    /// The tag byte.
    tag:   u8,
    /// The raw value field.
    value: &'a [u8],
  },
  /// A value with an extension type (`0x7F`), whose syntax isn't known.
  Extension {
    /// The 4-byte extension type.
    kind:  u32,
    /// The value field, without the extension type prefix.
    value: &'a [u8],
  },
}

/// Interprets a value field according to its tag.
///
/// `value` is the value field as found in a
/// [`Token::Value`](crate::Token::Value), so for extension tags it excludes the
/// 4-byte type prefix.
///
/// This checks only what RFC 8010 declares about each syntax: byte counts,
/// length prefixes, and single-byte codes. Tags not defined by RFC 8010 either
/// yield [`DecodedValue::Unassigned`] or [`DecodedValue::Extension`].
pub fn decode_value(
  tag: ValueTag,
  value: &[u8],
) -> Result<DecodedValue<'_>, DecodeValueError> {
  // for simplicity
  use DecodedValue as V;

  Ok(match tag {
    ValueTag::Extension { kind } => V::Extension { kind, value },

    // value is not used for out-of-band values
    ValueTag::Standard(tag @ 0x10..=0x1F) => V::OutOfBand { tag },

    ValueTag::INTEGER => {
      V::Integer(i32::from_be_bytes(try_fixed::<4>(tag, value)?))
    }
    ValueTag::BOOLEAN => match try_fixed::<1>(tag, value)? {
      [0x00] => V::Boolean(false),
      [0x01] => V::Boolean(true),
      [other] => return Err(DecodeValueError::Boolean(other)),
    },
    ValueTag::ENUM => V::Enum(i32::from_be_bytes(try_fixed(tag, value)?)),

    ValueTag::OCTETSTRING_WITH_AN_UNSPECIFIED_FORMAT => V::OctetString(value),
    ValueTag::DATETIME => {
      V::DateTime(DateTime::from_bytes(try_fixed::<11>(tag, value)?)?)
    }
    ValueTag::RESOLUTION => {
      let bytes = try_fixed::<9>(tag, value)?;
      V::Resolution(Resolution {
        cross_feed: i32::from_be_bytes(bytes[0..4].try_into().unwrap()),
        feed:       i32::from_be_bytes(bytes[4..8].try_into().unwrap()),
        units:      ResolutionUnits(i8::from_be_bytes([bytes[8]])),
      })
    }
    ValueTag::RANGE_OF_INTEGER => {
      let bytes = try_fixed::<8>(tag, value)?;
      V::RangeOfInteger {
        lower: i32::from_be_bytes(bytes[0..4].try_into().unwrap()),
        upper: i32::from_be_bytes(bytes[4..8].try_into().unwrap()),
      }
    }
    ValueTag::BEG_COLLECTION => {
      try_fixed::<0>(tag, value)?;
      V::BegCollection
    }
    ValueTag::TEXT_WITH_LANGUAGE => {
      let (language, text) = with_language(tag, value)?;
      V::TextWithLanguage { language, text }
    }
    ValueTag::NAME_WITH_LANGUAGE => {
      let (language, name) = with_language(tag, value)?;
      V::NameWithLanguage { language, name }
    }
    ValueTag::END_COLLECTION => {
      try_fixed::<0>(tag, value)?;
      V::EndCollection
    }

    ValueTag::TEXT_WITHOUT_LANGUAGE => V::TextWithoutLanguage(value),
    ValueTag::NAME_WITHOUT_LANGUAGE => V::NameWithoutLanguage(value),
    ValueTag::KEYWORD => V::Keyword(value),
    ValueTag::URI => V::Uri(value),
    ValueTag::URI_SCHEME => V::UriScheme(value),
    ValueTag::CHARSET => V::Charset(value),
    ValueTag::NATURAL_LANGUAGE => V::NaturalLanguage(value),
    ValueTag::MIME_MEDIA_TYPE => V::MimeMediaType(value),
    ValueTag::MEMBER_ATTR_NAME => V::MemberAttrName(value),

    ValueTag::Standard(byte) => V::Unassigned { tag: byte, value },
  })
}

/// Requires `value` to be exactly `N` bytes.
fn try_fixed<const N: usize>(
  tag: ValueTag,
  value: &[u8],
) -> Result<[u8; N], DecodeValueError> {
  value.try_into().map_err(|_| DecodeValueError::Length {
    tag,
    expected: N,
    actual: value.len(),
  })
}

/// Splits a `*WithLanguage` value into its language and string parts.
fn with_language(
  tag: ValueTag,
  value: &[u8],
) -> Result<(&[u8], &[u8]), DecodeValueError> {
  let (language, rest) = take_prefixed(tag, value)?;
  let (string, rest) = take_prefixed(tag, rest)?;

  if !rest.is_empty() {
    return Err(DecodeValueError::TrailingBytes {
      tag,
      count: rest.len(),
    });
  }

  Ok((language, string))
}

/// Takes a field prefixed by a 2-byte length off the front of `b`.
fn take_prefixed(
  tag: ValueTag,
  b: &[u8],
) -> Result<(&[u8], &[u8]), DecodeValueError> {
  let truncated = DecodeValueError::Truncated { tag };
  let (len, rest) = b.split_first_chunk::<2>().ok_or(truncated)?;
  let len = usize::from(u16::from_be_bytes(*len));
  rest.split_at_checked(len).ok_or(truncated)
}

/// A `dateTime` value: the 11-byte `DateAndTime` of RFC 2579.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct DateTime {
  pub year:          u16,
  pub month:         u8,
  pub day:           u8,
  pub hour:          u8,
  pub minutes:       u8,
  pub seconds:       u8,
  pub deci_seconds:  u8,
  pub utc_direction: UtcDirection,
  pub utc_hours:     u8,
  pub utc_minutes:   u8,
}

/// The direction of a [`DateTime`]'s offset from UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UtcDirection {
  /// `'+'`, ahead of UTC.
  Ahead,
  /// `'-'`, behind UTC.
  Behind,
}

impl DateTime {
  fn from_bytes(value: [u8; 11]) -> Result<Self, DecodeValueError> {
    let [
      y0,
      y1,
      month,
      day,
      hour,
      minutes,
      seconds,
      deci_seconds,
      dir,
      utc_hours,
      utc_minutes,
    ] = value;

    let utc_direction = match dir {
      b'+' => UtcDirection::Ahead,
      b'-' => UtcDirection::Behind,
      other => return Err(DecodeValueError::UtcDirection(other)),
    };

    Ok(Self {
      year: u16::from_be_bytes([y0, y1]),
      month,
      day,
      hour,
      minutes,
      seconds,
      deci_seconds,
      utc_direction,
      utc_hours,
      utc_minutes,
    })
  }

  /// Whether or not every field is within the allowed range from RFC 2579.
  #[must_use]
  pub fn in_range(&self) -> bool {
    (1..=12).contains(&self.month)
      && (1..=31).contains(&self.day)
      && self.hour <= 23
      && self.minutes <= 59
      && self.seconds <= 60
      && self.deci_seconds <= 9
      && self.utc_hours <= 13
      && self.utc_minutes <= 59
  }

  /// The signed offset from UTC, in minutes.
  #[must_use]
  pub fn utc_offset_minutes(&self) -> i16 {
    let minutes = i16::from(self.utc_hours) * 60 + i16::from(self.utc_minutes);
    match self.utc_direction {
      UtcDirection::Ahead => minutes,
      UtcDirection::Behind => -minutes,
    }
  }
}

/// A `resolution` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolution {
  /// Resolution in the cross-feed direction.
  pub cross_feed: i32,
  /// Resolution in the feed direction.
  pub feed:       i32,
  /// The units both resolutions are in.
  pub units:      ResolutionUnits,
}

/// The units of a [`Resolution`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionUnits(pub i8);

#[allow(missing_docs)]
impl ResolutionUnits {
  pub const DOTS_PER_CENTIMETER: Self = Self(4);
  pub const DOTS_PER_INCH: Self = Self(3);
}

/// An error returned by [`decode_value`] when a value field doesn't fit its
/// tag's syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeValueError {
  /// A fixed-length syntax had the wrong number of bytes.
  Length {
    /// The value's tag.
    tag:      ValueTag,
    /// The byte count the syntax requires.
    expected: usize,
    /// The byte count found.
    actual:   usize,
  },
  /// A `boolean` byte was neither `0x00` nor `0x01`.
  Boolean(u8),
  /// A `dateTime` direction byte was neither `'+'` nor `'-'`.
  UtcDirection(u8),
  /// A length prefix in a `*WithLanguage` value ran past the end, or was
  /// missing.
  Truncated {
    /// The value's tag.
    tag: ValueTag,
  },
  /// bytes were left over after the fields of a `*WithLanguage` value.
  TrailingBytes {
    /// The value's tag.
    tag:   ValueTag,
    /// The number of bytes left over.
    count: usize,
  },
}

impl fmt::Display for DecodeValueError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Length {
        tag,
        expected,
        actual,
      } => write!(
        f,
        "a {tag:?} value should be {expected} bytes, found {actual}"
      ),
      Self::Boolean(b) => {
        write!(f, "a boolean byte was {b:#04x}, not 0x00 or 0x01")
      }
      Self::UtcDirection(b) => {
        write!(f, "a dateTime UTC direction was {b:#04x}, not '+' or '-'")
      }
      Self::Truncated { tag } => {
        write!(f, "a length prefix in a {tag:?} value runs past its end")
      }
      Self::TrailingBytes { tag, count } => {
        write!(f, "{count} bytes were left over after a {tag:?} value")
      }
    }
  }
}

impl Error for DecodeValueError {}
