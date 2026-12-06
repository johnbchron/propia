use std::str::from_utf8;

use ipp_message::{
  AttrRef, GroupRef, Message,
  edit::{Edit, Value},
  ipp_wire::ValueTag,
};

/// A parsed IPP endpoint. Does not contain path or query string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
  /// `ipp` or `ipps`.
  pub scheme: String,
  /// Lowercased host, with brackets kept for IPv6 literals.
  pub host:   String,
  pub port:   u16,
}

impl Endpoint {
  /// Parses a scheme and an authority (`[userinfo@]host[:port]`).
  pub fn parse(scheme: &[u8], authority: &[u8]) -> Option<Self> {
    let scheme = from_utf8(scheme).ok()?.to_ascii_lowercase();

    let authority = from_utf8(authority).ok()?;

    // shed any userinfo before the last @
    let host_and_port =
      authority.rsplit_once('@').map_or(authority, |(_, h)| h);

    // split host and port, getting the default port if not present
    let (host, port) = match host_and_port.rsplit_once(':') {
      // a ':' inside an IPv6 literal isn't a port separator
      Some((h, p)) if !p.contains(']') => (h, p.parse().ok()?),
      _ => (host_and_port, port_for_scheme(&scheme)?),
    };

    Some(Self {
      scheme,
      host: host.to_ascii_lowercase(),
      port,
    })
  }

  /// Whether two endpoints point to the same host and port.
  pub fn same_place(&self, other: &Self) -> bool {
    self.host == other.host && self.port == other.port
  }

  /// The endpoint as a string, omitting the port if possible.
  pub fn prefix(&self) -> String {
    if port_for_scheme(&self.scheme) == Some(self.port) {
      format!("{}://{}", self.scheme, self.host)
    } else {
      format!("{}://{}:{}", self.scheme, self.host, self.port)
    }
  }

  pub fn host_and_port(&self) -> (String, u16) {
    (self.host.clone(), self.port)
  }
}

/// The default port for a given scheme.
fn port_for_scheme(scheme: &str) -> Option<u16> {
  match scheme {
    "ipp" | "ipps" => Some(631),
    "http" => Some(80),
    "https" => Some(443),
    _ => None,
  }
}

/// Splits `scheme://authority<rest>` into scheme, authority, and rest.
pub fn split_uri(uri: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
  let separator = uri.windows(3).position(|w| w == b"://")?;

  let (scheme, after) = (&uri[..separator], &uri[separator + 3..]);

  // path and query string
  let end = after
    .iter()
    .position(|b| matches!(b, b'/' | b'?' | b'#'))
    .unwrap_or(after.len());

  Some((scheme, &after[..end], &after[end..]))
}

/// Moves IPP URIs that point at one side of the proxy over to the other.
#[derive(Clone, Debug)]
pub struct Rewriter {
  /// Every name the source side is known by (scheme is ignored).
  pub from: Vec<Endpoint>,
  /// Where matching URIs should point instead.
  pub to:   Endpoint,
}

impl Rewriter {
  /// Returns the rewritten URI if `uri` is an IPP URI for a `from` endpoint.
  fn rewrite(&self, uri: &[u8]) -> Option<Vec<u8>> {
    let (scheme, authority, rest) = split_uri(uri)?;
    // only IPP endpoints: http(s) URIs (icons, web pages) are fetched with GET,
    // which this proxy doesn't forward
    if !matches!(scheme, b"ipp" | b"ipps" | b"IPP" | b"IPPS") {
      return None;
    }
    let found = Endpoint::parse(scheme, authority)?;
    if !self.from.iter().any(|e| e.same_place(&found)) {
      return None;
    }
    let mut out = self.to.prefix().into_bytes();
    out.extend_from_slice(rest);
    Some(out)
  }

  /// Rewrites every matching `uri` value in the message, including those nested
  /// in collections, then fixes up the advertised endpoint lists.
  pub fn apply<'m>(&self, msg: &'m Message, edit: &mut Edit<'m>) {
    for group in msg.groups() {
      for attr in group.attrs() {
        self.visit(attr, edit);
      }
      self.fix_advertised(group, edit);
    }
  }

  fn visit<'m>(&self, attr: AttrRef<'m>, edit: &mut Edit<'m>) {
    for (i, value) in attr.values().enumerate() {
      if value.is_collection() {
        value.members().for_each(|m| self.visit(m, edit));
      } else if value.tag() == ValueTag::URI
        && let Some(new) = self.rewrite(value.bytes())
      {
        let new = Value::scalar(ValueTag::URI, new).expect("uri tag is valid");
        edit.replace_value(attr, i, new);
      }
    }
  }

  /// `printer-uri-supported` is parallel to `uri-security-supported` and
  /// `uri-authentication-supported`. Once `ipp://` and `ipps://` variants are
  /// collapsed onto one target they become duplicates, so keep the first of
  /// each, drop the same indices from the parallel attributes, and make the
  /// security match the target's scheme.
  fn fix_advertised<'m>(&self, group: GroupRef<'m>, edit: &mut Edit<'m>) {
    let Some(uris) = group.get("printer-uri-supported") else {
      return;
    };

    let mut seen = Vec::new();
    let mut drop = Vec::new();
    for (i, v) in uris.values().enumerate() {
      let target = self
        .rewrite(v.bytes())
        .unwrap_or_else(|| v.bytes().to_vec());
      if seen.contains(&target) {
        drop.push(i);
      } else {
        seen.push(target);
      }
    }

    let parallel = [
      "printer-uri-supported",
      "uri-security-supported",
      "uri-authentication-supported",
    ];
    for attr in parallel.into_iter().filter_map(|n| group.get(n)) {
      for &i in drop.iter().filter(|&&i| i < attr.values().len()) {
        edit.remove_value(attr, i);
      }
    }

    // the client now reaches each rewritten URI over the target's scheme
    let security = if self.to.scheme == "ipps" {
      "tls"
    } else {
      "none"
    };
    if let Some(sec) = group.get("uri-security-supported") {
      for (i, v) in uris.values().enumerate() {
        if !drop.contains(&i)
          && i < sec.values().len()
          && self.rewrite(v.bytes()).is_some()
        {
          edit.replace_value(sec, i, Value::keyword(security));
        }
      }
    }
  }
}
