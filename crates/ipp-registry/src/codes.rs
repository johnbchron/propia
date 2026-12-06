use crate::def::{DefStatus, Xref};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Operation(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StatusCode(pub u16);

impl StatusCode {
  pub fn class(self) -> StatusClass {
    match self.0 {
      0x0000..=0x00FF => StatusClass::Successful,
      0x0100..=0x01FF => StatusClass::Informational,
      0x0300..=0x03FF => StatusClass::Redirection,
      0x0400..=0x04FF => StatusClass::ClientError,
      0x0500..=0x05FF => StatusClass::ServerError,
      _ => StatusClass::Unassigned,
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusClass {
  Successful,    // 0x0000..=0x00FF
  Informational, // 0x0100..=0x01FF
  Redirection,   // 0x0300..=0x03FF
  ClientError,   // 0x0400..=0x04FF
  ServerError,   // 0x0500..=0x05FF
  Unassigned,
}

/// Represents a range of code values marked with a given status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeRange {
  pub start: u16,
  pub end:   u16,
  pub kind:  RangeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeKind {
  Unassigned,
  Reserved(&'static str),
  Vendor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnumSet {
  pub attribute: &'static str,
  pub values:    &'static [EnumInfo],
}

impl EnumSet {
  pub fn get(&self, value: i32) -> Option<&'static EnumInfo> {
    let values = self.values;
    values
      .binary_search_by_key(&value, |i| i.value)
      .ok()
      .map(|i| &values[i])
  }

  pub fn by_name(&self, name: &[u8]) -> Option<&'static EnumInfo> {
    self.values.iter().find(|i| i.name.as_bytes() == name)
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnumInfo {
  pub value:  i32,
  pub name:   &'static str,
  pub status: DefStatus,
  pub xrefs:  &'static [Xref],
}

/// Implemented by every generated enum value type.
pub trait EnumType: Copy + Eq {
  const SET: &'static EnumSet;
  fn from_raw(raw: i32) -> Self;
  fn raw(self) -> i32;
  fn info(self) -> Option<&'static EnumInfo> {
    Self::SET.get(self.raw())
  }
  fn name(self) -> Option<&'static str> {
    self.info().map(|i| i.name)
  }
}
