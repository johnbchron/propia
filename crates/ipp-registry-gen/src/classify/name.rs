use std::{fmt, sync::Arc};

use miette::SourceSpan;

use super::{extract_non_empty_field, finish_without_leftover_fields};
use crate::load::{RawRecord, Xref};

pub struct NameRow {
  pub name:   (String, SourceSpan),
  pub xrefs:  Vec<Xref>,
  pub origin: (SourceSpan, Arc<str>),
}

impl fmt::Debug for NameRow {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("NameRow")
      .field("name", &self.name)
      .field("xrefs", &self.xrefs)
      // don't debug the whole source doc
      .field("origin", &self.origin.0)
      .finish()
  }
}

impl TryFrom<RawRecord> for NameRow {
  type Error = miette::Report;

  fn try_from(mut record: RawRecord) -> Result<Self, Self::Error> {
    let (name, name_span) = extract_non_empty_field(&mut record, "name")?;

    finish_without_leftover_fields(&record)?;

    Ok(NameRow {
      name:   (name, name_span),
      xrefs:  record.xrefs,
      origin: (record.span, record.source),
    })
  }
}
