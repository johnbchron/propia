mod code;
mod enums;
mod name;

use miette::{Context, LabeledSpan, SourceSpan, miette};

use self::{code::CodeRow, enums::EnumRow, name::NameRow};
use crate::load::RawRecord;

#[derive(Default, Debug)]
pub struct Rows {
  pub enums:            Vec<EnumRow>,
  pub group_tags:       Vec<CodeRow>,
  pub out_of_band_tags: Vec<CodeRow>,
  pub syntax_tags:      Vec<CodeRow>,
  pub operations:       Vec<NameRow>,
  pub status_codes:     Vec<CodeRow>,
}

/// Pulls out a field and makes sure it's not empty.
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

/// Pulls out a field if it exists and is not empty.
fn extract_optional_field(
  record: &mut RawRecord,
  field_name: &str,
) -> Option<(String, SourceSpan)> {
  // no text field means the tag existed but was self-closing
  record.fields.remove(field_name).flatten()
}

/// Asserts that the record has no fields left over.
fn finish_without_leftover_fields(record: &RawRecord) -> miette::Result<()> {
  if record.fields.is_empty() {
    return Ok(());
  }

  Err(
    miette!(
      labels = vec![LabeledSpan::at(record.span, "the record")],
      "a record had leftover fields"
    )
    .with_source_code(record.source.clone()),
  )
}

pub fn classify_records(
  input: impl IntoIterator<Item = RawRecord>,
) -> miette::Result<Rows> {
  let mut rows = Rows::default();

  for record in input {
    match record.registry_id.as_ref() {
      "ipp-registrations-6" => {
        let enum_row = EnumRow::try_from(record)
          .context("failed to read enum row from record")?;
        rows.enums.push(enum_row);
      }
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
      "ipp-registrations-10" => {
        let name_row = NameRow::try_from(record)
          .context("failed to read name row from record")?;
        rows.operations.push(name_row);
      }
      "ipp-registrations-11" => {
        let code_row = CodeRow::try_from(record)
          .context("failed to read code row from record")?;
        rows.status_codes.push(code_row);
      }
      _ => (),
    }
  }

  tracing::info!(
    enum_rows = rows.enums.len(),
    group_tag_rows = rows.group_tags.len(),
    out_of_band_tag_rows = rows.out_of_band_tags.len(),
    syntax_tag_rows = rows.syntax_tags.len(),
    operation_rows = rows.operations.len(),
    status_code_rows = rows.status_codes.len(),
    "classified record rows"
  );

  Ok(rows)
}
