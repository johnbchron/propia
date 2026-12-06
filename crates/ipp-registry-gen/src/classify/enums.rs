use std::{fmt, sync::Arc};

use miette::SourceSpan;

use super::{
  extract_non_empty_field, extract_optional_field,
  finish_without_leftover_fields,
};
use crate::load::RawRecord;

pub struct EnumRow {
  pub value:     Option<(String, SourceSpan)>,
  pub name:      Option<(String, SourceSpan)>,
  pub attribute: (String, SourceSpan),
  pub syntax:    (String, SourceSpan),
  pub origin:    (SourceSpan, Arc<str>),
}

impl fmt::Debug for EnumRow {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("Enum")
      .field("value", &self.value)
      .field("name", &self.name)
      .field("attribute", &self.attribute)
      .field("syntax", &self.syntax)
      // don't debug the whole source doc
      .field("origin", &self.origin.0)
      .finish()
  }
}

impl TryFrom<RawRecord> for EnumRow {
  type Error = miette::Report;

  fn try_from(mut record: RawRecord) -> Result<Self, Self::Error> {
    let value = extract_optional_field(&mut record, "value");
    let name = extract_optional_field(&mut record, "name");
    let attribute = extract_non_empty_field(&mut record, "attribute")?;
    let syntax = extract_non_empty_field(&mut record, "syntax")?;

    finish_without_leftover_fields(&record)?;

    Ok(EnumRow {
      value,
      name,
      attribute,
      syntax,
      origin: (record.span, record.source),
    })
  }
}
