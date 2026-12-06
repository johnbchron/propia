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
  };
}
