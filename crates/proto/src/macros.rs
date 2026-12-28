/// Defines a Newtonsoft.Json-compatible protocol message.
///
/// Every protocol message has a `JType` discriminator. Property order matches
/// the C# class declarations, property names use PascalCase, missing fields
/// fall back to `Default`, and present `null` values deserialize as that
/// field's default instead of failing.
macro_rules! protocol_message {
    (@default $ty:ty, $default:expr) => {
        $default
    };
    (@default $ty:ty) => {
        <$ty as Default>::default()
    };
    (
        $(#[$meta:meta])*
        pub struct $name:ident($jtype:literal) {
            $(
                $(#[$field_meta:meta])*
                pub $field:ident: $ty:ty $(= $default:expr)?,
            )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(default, rename_all = "PascalCase")]
        pub struct $name {
            #[serde(deserialize_with = "crate::dotnet_serde::deserialize_or_default")]
            pub j_type: String,
            $(
                $(#[$field_meta])*
                #[serde(deserialize_with = "crate::dotnet_serde::deserialize_or_default")]
                pub $field: $ty,
            )*
        }

        impl $name {
            pub const J_TYPE: &'static str = $jtype;
        }

        impl Default for $name {
            fn default() -> Self {
                Self {
                    j_type: $jtype.to_owned(),
                    $(
                        $field: protocol_message!(@default $ty $(, $default)?),
                    )*
                }
            }
        }
    };
}
