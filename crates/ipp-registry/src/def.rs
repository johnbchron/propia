#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DefStatus {
  Current,
  UnderReview,
  Deprecated,
  Obsolete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Xref {
  pub kind:  XrefKind,
  pub data:  &'static str,
  pub label: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XrefKind {
  Rfc,
  Uri,
  Other,
}
