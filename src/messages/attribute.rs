use laravel_aws::sns::types::MessageAttributeValue;
use serde::{Deserialize, Serialize};

use crate::Error;

/// The value of a message attribute, with its SNS data type.
///
/// A string converts to a `String`, a number to a `Number`, and a `Vec` of strings to a
/// `String.Array`:
///
/// ```
/// use laravel_sns_channel::AttributeValue;
///
/// assert_eq!(AttributeValue::from("shipped"), AttributeValue::String("shipped".into()));
/// assert_eq!(AttributeValue::from(42), AttributeValue::Number("42".into()));
/// assert_eq!(
///     AttributeValue::from(vec!["eu", "us"]),
///     AttributeValue::StringArray(vec!["eu".into(), "us".into()]),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeValue {
    /// A `String`.
    String(String),
    /// A `Number`, written in decimal, such as `42` or `-0.5`.
    Number(String),
    /// A `String.Array`, which SNS takes as a JSON array.
    StringArray(Vec<String>),
}

impl AttributeValue {
    /// The value as the SDK sends it.
    pub(crate) fn to_sdk(&self) -> laravel::Result<MessageAttributeValue> {
        let (data_type, value) = match self {
            Self::String(value) => ("String", value.clone()),
            Self::Number(value) => ("Number", value.clone()),
            Self::StringArray(values) => ("String.Array", serde_json::to_string(values)?),
        };

        Ok(MessageAttributeValue::builder()
            .data_type(data_type)
            .string_value(value)
            .build()?)
    }
}

impl From<&str> for AttributeValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for AttributeValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<Vec<String>> for AttributeValue {
    fn from(values: Vec<String>) -> Self {
        Self::StringArray(values)
    }
}

impl From<Vec<&str>> for AttributeValue {
    fn from(values: Vec<&str>) -> Self {
        Self::StringArray(values.into_iter().map(str::to_owned).collect())
    }
}

macro_rules! numbers {
    ($($number:ty),*) => {
        $(
            impl From<$number> for AttributeValue {
                fn from(value: $number) -> Self {
                    Self::Number(value.to_string())
                }
            }
        )*
    };
}

numbers!(i32, i64, u32, u64, f64);

/// Check an attribute's name as SNS does: 1 to 256 letters, digits, `_`, `-` and `.`, with no
/// `.` first, last or twice in a row. Names starting with `AWS.` pass, since SNS takes its SMS and
/// mobile push options as attributes of those names.
pub(crate) fn check_name(name: &str) -> Result<(), Error> {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.');
    let valid = (1..=256).contains(&name.len())
        && name.bytes().all(allowed)
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..");
    if !valid {
        return Err(Error::InvalidAttribute {
            name: name.to_owned(),
            reason: "must be 1 to 256 letters, digits, `_`, `-` and `.`, with no `.` first, last or twice in a row",
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_carry_their_sns_data_type() {
        let sent = |value: AttributeValue| {
            let value = value.to_sdk().unwrap();
            (
                value.data_type().to_owned(),
                value.string_value().unwrap().to_owned(),
            )
        };

        assert_eq!(sent("eu".into()), ("String".into(), "eu".into()));
        assert_eq!(sent(7_u64.into()), ("Number".into(), "7".into()));
        assert_eq!(sent((-0.25).into()), ("Number".into(), "-0.25".into()));
        assert_eq!(
            sent(vec!["a", "b\"c"].into()),
            ("String.Array".into(), r#"["a","b\"c"]"#.into())
        );
    }

    #[test]
    fn names_follow_snss_rules() {
        for name in [
            "order_id",
            "store-1",
            "AWS.SNS.SMS.SenderID",
            &"a".repeat(256),
        ] {
            assert_eq!(check_name(name), Ok(()), "{name}");
        }

        for name in [
            "",
            ".order",
            "order.",
            "order..id",
            "order id",
            "ordér",
            &"a".repeat(257),
        ] {
            assert!(check_name(name).is_err(), "{name:?} should be refused");
        }
    }
}
