// crates/ipp-registry/src/macros.rs
macro_rules! enum_type {
  (
    $(#[$meta:meta])*
    pub struct $ty:ident for $attr:literal;
    $(
      $(#[$vmeta:meta])*
      $konst:ident = $value:literal, $name:literal, $status:ident,
        [$($xref:path),*];
    )*
  ) => {
    $(#[$meta])*
    #[derive(Clone, Debug, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub struct $ty(pub i32);

    impl $ty {
      $( $(#[$vmeta])* pub const $konst: Self = Self($value); )*
    }

    impl $crate::codes::EnumType for $ty {
      const SET: &'static $crate::codes::EnumSet = &$crate::codes::EnumSet {
        attribute: $attr,
        values: &[$(
          $crate::codes::EnumInfo {
            value: $value,
            name: $name,
            status: $crate::def::DefStatus::$status,
            xrefs: &[$($xref),*],
          },
        )*],
      };
      fn from_raw(raw: i32) -> Self { Self(raw) }
      fn raw(self) -> i32 { self.0 }
    }

    // impl<'a> $crate::value::FromDecoded<'a> for $ty {
    //   fn from_decoded(v: ::ipp_wire::DecodedValue<'a>) -> Option<Self> {
    //     match v {
    //       ::ipp_wire::DecodedValue::Enum(n) => Some(Self(n)),
    //       _ => None,
    //     }
    //   }
    // }

    // impl ::core::fmt::Debug for $ty {
    //   fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
    //     $crate::codes::debug_enum(*self, stringify!($ty), f)
    //   }
    // }
  };
}
