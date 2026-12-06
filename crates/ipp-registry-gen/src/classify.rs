use std::{fmt, sync::Arc};

use miette::{Context, LabeledSpan, SourceSpan, miette};

use crate::load::{RawRecord, Xref};

#[derive(Default, Debug)]
pub struct Rows {
  group_tags: Vec<CodeRow>,
  out_of_band_tags: Vec<CodeRow>,
  syntax_tags: Vec<CodeRow>,
}

pub struct CodeRow {
  name: (String, SourceSpan),
  value: (String, SourceSpan),
  xrefs: Vec<Xref>,
  origin: (SourceSpan, Arc<str>),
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

fn extract_non_empty_field(
  record: &mut RawRecord,
  field_name: &str,
) -> miette::Result<(String, SourceSpan)> {
  let record_span = LabeledSpan::at(record.span, "the record");

  record
    .fields
    .remove(field_name)
    .ok_or(
      miette!(
        labels = vec![record_span.clone()],
        "record did not contain a `{field_name}` field"
      )
      .with_source_code(record.source.clone()),
    )?
    .ok_or(
      miette!(
        labels = vec![record_span.clone()],
        "no text node for `{field_name}` field in raw record"
      )
      .with_source_code(record.source.clone()),
    )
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

pub fn classify_records(
  input: impl IntoIterator<Item = RawRecord>,
) -> miette::Result<Rows> {
  let mut rows = Rows::default();

  for record in input {
    match record.registry_id.as_ref() {
      "ipp-registrations-7" => {
        let code_row = CodeRow::try_from(record)
          .context("failed to read code row from record")?;
        rows.group_tags.push(code_row);
      }
      "ipp-registrations-8" => {
        let code_row = CodeRow::try_from(record)
          .context("failed to read code row from record")?;
        rows.out_of_band_tags.push(code_row);
      }
      "ipp-registrations-9" => {
        let code_row = CodeRow::try_from(record)
          .context("failed to read code row from record")?;
        rows.syntax_tags.push(code_row);
      }
      _ => (),
    }
  }

  Ok(rows)
}
