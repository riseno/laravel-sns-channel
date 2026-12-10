use crate::Error;

/// Where one publish goes: a route, or a message's [`topic`](crate::SnsMessage::topic), checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// A phone number in E.164 form, as SNS's `PhoneNumber`.
    Phone(String),
    /// A topic's ARN, as SNS's `TopicArn`.
    Topic { arn: String, fifo: bool },
    /// A mobile platform endpoint's ARN, as SNS's `TargetArn`.
    Endpoint(String),
}

impl Target {
    /// The target of a route: an ARN when it starts with `arn:`, and otherwise a phone number.
    pub(crate) fn parse(route: &str) -> Result<Self, Error> {
        if route.starts_with("arn:") {
            arn(route)
        } else {
            phone(route).map(Self::Phone)
        }
    }

    /// The target of a topic ARN.
    pub(crate) fn topic(topic: &str) -> Result<Self, Error> {
        match arn(topic)? {
            target @ Self::Topic { .. } => Ok(target),
            _ => Err(Error::NotATopic(topic.to_owned())),
        }
    }
}

/// The number in E.164 form, without the spaces, dashes, dots and parentheses it may be written
/// with, as Laravel's own SMS channel takes it: a `+`, then 7 to 15 digits, the first not `0`.
fn phone(number: &str) -> Result<String, Error> {
    let normalized: String = number
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.' | '(' | ')'))
        .collect();
    let digits = normalized.strip_prefix('+').unwrap_or_default();
    let valid = (7..=15).contains(&digits.len())
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && !digits.starts_with('0');
    if !valid {
        return Err(Error::InvalidPhoneNumber(number.to_owned()));
    }

    Ok(normalized)
}

/// The target of an SNS ARN, `arn:<partition>:sns:<region>:<account>:<resource>`, whose resource
/// is a topic's name or a platform endpoint, `endpoint/<platform>/<application>/<id>`.
fn arn(value: &str) -> Result<Target, Error> {
    let invalid = || Error::InvalidArn(value.to_owned());
    let label = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    };

    let parts: Vec<&str> = value.splitn(6, ':').collect();
    let ["arn", partition, "sns", region, account, resource] = parts[..] else {
        return Err(invalid());
    };
    if !partition.starts_with("aws")
        || !label(partition)
        || !label(region)
        || account.len() != 12
        || !account.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid());
    }

    if let Some(endpoint) = resource.strip_prefix("endpoint/") {
        let segments: Vec<&str> = endpoint.split('/').collect();
        if segments.len() != 3 || segments.iter().any(|segment| segment.is_empty()) {
            return Err(invalid());
        }
        return Ok(Target::Endpoint(value.to_owned()));
    }

    // A topic's name is 1 to 256 letters, digits, `_` and `-`, and a FIFO topic's ends in `.fifo`.
    let (name, fifo) = match resource.strip_suffix(".fifo") {
        Some(name) => (name, true),
        None => (resource, false),
    };
    let named = !name.is_empty()
        && resource.len() <= 256
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    if !named {
        return Err(invalid());
    }

    Ok(Target::Topic {
        arn: value.to_owned(),
        fifo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_normalize_to_e164_and_national_or_malformed_ones_are_refused() {
        for (number, normalized) in [
            ("+15555550123", "+15555550123"),
            ("+1 (555) 555-0123", "+15555550123"),
            ("+44 20.7946.0958", "+442079460958"),
            ("+6834002", "+6834002"),
        ] {
            assert_eq!(
                Target::parse(number),
                Ok(Target::Phone(normalized.to_owned())),
                "{number}"
            );
        }

        for number in [
            "",
            "555-0123",
            "15555550123",
            "+0155555501",
            "+123456",
            "+1234567890123456",
            "+1555555012x",
            "+1555\n5550123",
        ] {
            assert_eq!(
                Target::parse(number),
                Err(Error::InvalidPhoneNumber(number.to_owned())),
                "{number:?}"
            );
        }
    }

    #[test]
    fn topic_and_endpoint_arns_are_told_apart() {
        let topic = "arn:aws:sns:eu-west-1:123456789012:orders";
        let fifo = "arn:aws:sns:eu-west-1:123456789012:orders.fifo";
        let china = "arn:aws-cn:sns:cn-north-1:123456789012:Orders_2";
        let endpoint = "arn:aws:sns:eu-west-1:123456789012:endpoint/APNS/my-app/5e3e9847-3183-3f18-a7e8-671c3a57d4b3";

        assert_eq!(
            Target::parse(topic),
            Ok(Target::Topic {
                arn: topic.to_owned(),
                fifo: false
            })
        );
        assert_eq!(
            Target::parse(fifo),
            Ok(Target::Topic {
                arn: fifo.to_owned(),
                fifo: true
            })
        );
        assert!(matches!(
            Target::parse(china),
            Ok(Target::Topic { fifo: false, .. })
        ));
        assert_eq!(
            Target::parse(endpoint),
            Ok(Target::Endpoint(endpoint.to_owned()))
        );
    }

    #[test]
    fn malformed_and_other_services_arns_are_refused() {
        let long = format!("arn:aws:sns:eu-west-1:123456789012:{}", "a".repeat(257));

        for arn in [
            "arn:aws:sqs:eu-west-1:123456789012:orders",
            "arn:aws:sns:eu-west-1:12345:orders",
            "arn:aws:sns::123456789012:orders",
            "arn:aws:sns:EU-WEST-1:123456789012:orders",
            "arn:other:sns:eu-west-1:123456789012:orders",
            "arn:aws:sns:eu-west-1:123456789012:",
            "arn:aws:sns:eu-west-1:123456789012:.fifo",
            "arn:aws:sns:eu-west-1:123456789012:orders.v2",
            "arn:aws:sns:eu-west-1:123456789012:orders:extra",
            "arn:aws:sns:eu-west-1:123456789012:app/APNS/my-app",
            "arn:aws:sns:eu-west-1:123456789012:endpoint/APNS/my-app",
            "arn:aws:sns:eu-west-1:123456789012:endpoint/APNS//5e3e9847",
            "arn:aws:sns:eu-west-1",
            long.as_str(),
        ] {
            assert_eq!(
                Target::parse(arn),
                Err(Error::InvalidArn(arn.to_owned())),
                "{arn}"
            );
        }
    }

    #[test]
    fn a_topic_must_be_a_topic() {
        let endpoint = "arn:aws:sns:eu-west-1:123456789012:endpoint/GCM/my-app/5e3e9847";

        assert_eq!(
            Target::topic(endpoint),
            Err(Error::NotATopic(endpoint.to_owned()))
        );
        assert_eq!(
            Target::topic("+15555550123"),
            Err(Error::InvalidArn("+15555550123".to_owned()))
        );
    }
}
