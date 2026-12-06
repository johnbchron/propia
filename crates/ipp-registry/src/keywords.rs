use crate::def::{Category, DefStatus, Xref};

/// Describes a set of keywords for an attribute.
pub struct KeywordSet {
  /// The attribute that the keyword set describes.
  pub attribute:         &'static str,
  /// The keywords in the set.
  pub values:            &'static [KeywordInfo],
  /// Categories for which any of their attribute names can also be used as a
  /// keyword in this set.
  pub included_names_of: &'static [Category],
}

impl KeywordSet {
  /// Finds the info for a keyword in the set, by value.
  fn get<'s>(&'s self, value: &[u8]) -> Option<&'s KeywordInfo> {
    self.values.iter().find(|i| value == i.value.as_bytes())
  }
}

/// Info for a specific keyword.
pub struct KeywordInfo {
  /// The keyword string itself.
  pub value:  &'static str,
  /// The spec status of the keyword (obsolete, under review, etc).
  pub status: DefStatus,
  // `type` column
  pub kind:   Option<&'static str>,
  pub xrefs:  &'static [Xref],
}

/// Trait to unify behavior between different keyword families.
pub trait KeywordType<'a>: Copy + Eq {
  /// The set of all keywords for an attribute.
  const SET: &'static KeywordSet;

  /// Constructs an instance from bytes.
  fn from_bytes(bytes: &'a [u8]) -> Self;

  /// Returns the bytes of the keyword.
  fn as_bytes(self) -> &'a [u8];

  /// Finds the info for this keyword, if it's in the registered set.
  fn info(self) -> Option<&'static KeywordInfo> {
    Self::SET.get(self.as_bytes())
  }

  /// Indicates whether this keyword is in the registered set.
  fn is_registered(self) -> bool {
    self.info().is_some()
  }
}
