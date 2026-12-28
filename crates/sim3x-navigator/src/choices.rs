//! Settings that are one of a few values with names.

/// Writes an enumeration whose values have words on the screen. The first of them is the one
/// that holds until somebody chooses.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $value:ident => $words:expr,)+ }) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
        )]
        pub enum $name {
            #[default]
            $($(#[$about])* $value,)+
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
