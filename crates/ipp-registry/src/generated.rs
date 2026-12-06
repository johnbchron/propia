pub use self::{enums::*, operations::*, status::*, tags::*, xrefs::*};

pub const REGISTRY_UPDATED: &str = "2026-12-07";

pub(crate) mod xrefs {
  use crate::def::{Xref, XrefKind};

  pub const RFC8011: Xref = Xref {
    kind:  XrefKind::Rfc,
    data:  "rfc8011",
    label: None,
  };
}

pub(crate) mod enums {
  enum_type! {
    /// A `job-state` value.
    ///
    /// Also the value set of `output-device-job-states`.
    pub struct JobState for "job-state";

    /// `pending` ([RFC 8011](https://www.rfc-editor.org/rfc/rfc8011)).
    PENDING = 3, "pending", Current, [super::xrefs::RFC8011];
    /// `pending-held` ([RFC 8011](https://www.rfc-editor.org/rfc/rfc8011)).
    PENDING_HELD = 4, "pending-held", Current, [super::xrefs::RFC8011];
    // ...
  }
}

pub(crate) mod operations {}
pub(crate) mod status {}
pub(crate) mod tags {}
