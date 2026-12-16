use std::{
  fs,
  io::{BufReader, Read},
  sync::Arc,
};

use color_eyre::{Result, eyre::Context};
use tracing::instrument;

use crate::run_state::RunState;

#[derive(Clone)]
pub struct Source {
  source: Arc<str>,
}

impl AsRef<str> for Source {
  fn as_ref(&self) -> &str {
    &self.source
  }
}

#[instrument(
  skip_all,
  fields(
    source_path = state.source_path.display().to_string()
  )
)]
pub fn read_source(state: &RunState) -> Result<Source> {
  let file =
    fs::File::open(&state.source_path).context("failed to open source file")?;

  let mut contents = String::new();
  let mut reader = BufReader::new(file);
  reader
    .read_to_string(&mut contents)
    .context("failed to read file")?;

  Ok(Source {
    source: contents.into(),
  })
}
