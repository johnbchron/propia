use std::{collections::BTreeMap, fs, io::Read, sync::Arc};

use miette::{Context, IntoDiagnostic, LabeledSpan, SourceSpan, miette};

use crate::args::Args;

#[derive(Clone, Debug)]
pub struct RawRecord {
  /// The id of the registry.
  pub registry_id: String,
  /// The span containing the record.
  pub span:        SourceSpan,
  /// A handle to the original source.
  pub source:      Arc<str>,
  /// The fields of the record.
  pub fields:      BTreeMap<String, Option<(String, SourceSpan)>>,
  /// The xrefs included in the record.
  pub xrefs:       Vec<Xref>,
}

#[derive(Clone, Debug)]
pub struct Xref {
  /// The `type` field of the xref.
  pub kind:  String,
  /// The `data` field of the xref.
  pub data:  String,
  /// The text of the xref.
  pub label: Option<String>,
}

pub fn load_source(args: &Args) -> miette::Result<String> {
  let source_path = args.source_path()?;
  tracing::info!("using source path: {}", source_path.display());

  let mut source_file = fs::File::open(&source_path)
    .into_diagnostic()
    .with_context(|| {
      format!("failed to open IPP registrations file: {source_path:?}")
    })?;

  let mut source = String::new();
  source_file
    .read_to_string(&mut source)
    .into_diagnostic()
    .context("failed to read source file to end")?;
  tracing::info!(len = source.len(), "read source file");

  Ok(source)
}

pub fn load_records_from_source(
  source: Arc<str>,
) -> miette::Result<Vec<RawRecord>> {
  let tree = roxmltree::Document::parse(&source)
    .into_diagnostic()
    .context("failed to parse source as an XML document")?;

  let mut records = Vec::new();

  // iterator of all registries
  let registries = tree
    .root_element()
    .children()
    .filter(|n| n.has_tag_name("registry"));
  for registry in registries {
    // id of registry, i.e. `ipp-registrations-2`
    let id = registry
      .attribute("id")
      .ok_or_else(|| {
        miette!(
          labels = vec![LabeledSpan::at(registry.range(), "missing id")],
          "registry node did not contain an `id` attribute"
        )
        .with_source_code(source.clone())
      })?
      .to_owned();

    // iterate through all records in the registry
    let raw_records = registry.children().filter(|n| n.has_tag_name("record"));
    for record in raw_records {
      // collect all the fields, giving special treatment to xrefs
      let span = SourceSpan::from(record.range());
      let mut xrefs = Vec::new();
      let mut fields = BTreeMap::new();

      // iterate through each child element
      let raw_fields = record.children().filter(|n| n.is_element());
      for field in raw_fields {
        match field.tag_name().name() {
          // special xref treatment. error on missing fields
          "xref" => {
            let kind = field
              .attribute("type")
              .ok_or_else(|| {
                miette!(
                  labels = vec![LabeledSpan::at(field.range(), "missing type")],
                  "xref node did not contain a `type` attribute"
                )
                .with_source_code(source.clone())
              })?
              .to_owned();

            let data = field
              .attribute("data")
              .ok_or_else(|| {
                miette!(
                  labels = vec![LabeledSpan::at(field.range(), "missing data")],
                  "xref node did not contain a `data` attribute"
                )
                .with_source_code(source.clone())
              })?
              .to_owned();

            let label = field.text().map(ToOwned::to_owned);

            xrefs.push(Xref { kind, data, label })
          }
          // any other field
          kind => {
            // record the text child and its span
            let value = field.first_child().map(|c| {
              (
                c.text()
                  .unwrap_or_default()
                  .split_whitespace()
                  .collect::<Vec<_>>()
                  .join(" "),
                SourceSpan::from(c.range()),
              )
            });

            // error on duplicate fields within a record
            if fields.insert(kind.to_owned(), value).is_some() {
              return Err(
                miette!(
                  labels = vec![
                    LabeledSpan::new_primary_with_span(
                      Some("duplicate field".to_owned()),
                      field.range()
                    ),
                    LabeledSpan::at(record.range(), "containing record")
                  ],
                  "record contained duplicated <{kind}>"
                )
                .with_source_code(source.clone()),
              );
            }
          }
        }
      }

      records.push(RawRecord {
        registry_id: id.clone(),
        span,
        source: source.clone(),
        fields,
        xrefs,
      })
    }
  }

  tracing::info!(count = records.len(), "loaded raw records from source");

  Ok(records)
}
