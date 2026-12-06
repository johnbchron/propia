//! Definitions for attributes.

/// The registry's attribute category: the `<collection>` field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Category {
  Operation,
  JobTemplate,
  JobDescription,
  JobStatus,
  DocumentTemplate,
  DocumentDescription,
  DocumentStatus,
  PrinterDescription,
  PrinterStatus,
  SubscriptionTemplate,
  SubscriptionStatus,
  EventNotifications,
  ResourceDescription,
  ResourceStatus,
  SystemDescription,
  SystemStatus,
}

impl Category {
  /// The registry's spelling.
  pub fn registry_name(self) -> &'static str {
    match self {
      Category::Operation => "Operation",
      Category::JobTemplate => "Job Template",
      Category::JobDescription => "Job Description",
      Category::JobStatus => "Job Status",
      Category::DocumentTemplate => "Document Template",
      Category::DocumentDescription => "Document Description",
      Category::DocumentStatus => "Document Status",
      Category::PrinterDescription => "Printer Description",
      Category::PrinterStatus => "Printer Status",
      Category::SubscriptionTemplate => "Subscription Template",
      Category::SubscriptionStatus => "Subscription Status",
      Category::EventNotifications => "Event Notifications",
      Category::ResourceDescription => "Resource Description",
      Category::ResourceStatus => "Resource Status",
      Category::SystemDescription => "System Description",
      Category::SystemStatus => "System Status",
    }
  }
}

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
