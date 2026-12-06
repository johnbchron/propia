use crate::def::{Category, DefStatus};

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

/// Info for a specific keyword.
pub struct KeywordInfo {
  pub value:  &'static str,
  pub status: DefStatus,
}
