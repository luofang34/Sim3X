//! Settings that are one of a few values with names.

/// Writes an enumeration whose values have words on the screen. The first of them is the one
/// that holds until somebody chooses, if none is named: `Name = Value { ... }`.
macro_rules! choices {
    (
        $(#[$doc:meta])* $name:ident {
            $(#[$first_about:meta])* $first:ident => $first_words:expr,
            $($(#[$about:meta])* $value:ident => $words:expr,)*
        }
    ) => {
        choices!(
            $(#[$doc])* $name = $first {
                $(#[$first_about])* $first => $first_words,
                $($(#[$about])* $value => $words,)*
            }
        );
    };
    (
        $(#[$doc:meta])* $name:ident = $usual:ident {
            $($(#[$about:meta])* $value:ident => $words:expr,)+
        }
    ) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
        )]
        pub enum $name {
            $($(#[$about])* $value,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$usual
            }
        }

        impl $name {
            /// Every value, in the order of the list.
            pub const ALL: &'static [Self] = &[$(Self::$value,)+];
            /// Their words.
            pub const WORDS: &'static [&'static str] = &[$($words,)+];

            /// Its words.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$value => $words,)+
                }
            }
        }
    };
}

pub(crate) use choices;
