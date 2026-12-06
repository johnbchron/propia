use super::extract_non_empty_field;

use crate::load::RawRecord;

use std::{fmt, sync::Arc};

use crate::load::Xref;

use miette::{LabeledSpan, SourceSpan, miette};

pub struct CodeRow {
  pub name: (String, SourceSpan),
  pub value: (String, SourceSpan),
  pub xrefs: Vec<Xref>,
  pub origin: (SourceSpan, Arc<str>),
}

impl fmt::Debug for CodeRow {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("CodeRow")
      .field("name", &self.name)
      .field("value", &self.value)
      .field("xrefs", &self.xrefs)
      // don't debug the whole source doc
      .field("origin", &self.origin.0)
      .finish()
  }
}

impl TryFrom<RawRecord> for CodeRow {
  type Error = miette::Report;

  fn try_from(mut record: RawRecord) -> Result<Self, Self::Error> {
    let (name, name_span) = extract_non_empty_field(&mut record, "name")?;

    let (value, value_span) = extract_non_empty_field(&mut record, "value")?;

    if !record.fields.is_empty() {
      return Err(
        miette!(
          labels = vec![LabeledSpan::at(record.span, "the record")],
          "a record had leftover fields"
        )
        .with_source_code(record.source.clone()),
      );
    }

    Ok(CodeRow {
      name: (name, name_span),
      value: (value, value_span),
      xrefs: record.xrefs,
      origin: (record.span, record.source),
    })
  }
}
