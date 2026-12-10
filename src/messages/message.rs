use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::channels::target::Target;
use crate::messages::attribute::check_name;
use crate::{AttributeValue, Error};

const SMS_TYPE: &str = "AWS.SNS.SMS.SMSType";
const SENDER_ID: &str = "AWS.SNS.SMS.SenderID";
const MAX_PRICE: &str = "AWS.SNS.SMS.MaxPrice";
const ORIGINATION_NUMBER: &str = "AWS.MM.SMS.OriginationNumber";
const ENTITY_ID: &str = "AWS.MM.SMS.EntityId";
const TEMPLATE_ID: &str = "AWS.MM.SMS.TemplateId";

/// What the [`Sns`](crate::Sns) channel publishes: a text message, a topic message or a push.
///
/// The body goes to every protocol, unless [`protocol`](Self::protocol), [`apns`](Self::apns) or
/// [`fcm`](Self::fcm) gives one its own message. The SMS options are message attributes that SNS
/// reads, and that override the account's defaults:
///
/// ```
/// use laravel_sns_channel::SnsMessage;
///
/// let message = SnsMessage::new("Your code is 123456.")
///     .transactional()
///     .sender_id("MyShop")
///     .max_price(0.05);
/// ```
///
/// Nothing is checked while you build the message. The channel checks it as the notification is
/// built, so a message SNS would refuse fails in the code that sends it, before anything is sent
/// or queued.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
// A message queued by an older version, without a field this one added, still runs.
#[serde(default)]
#[must_use = "a message does nothing until it's sent"]
pub struct SnsMessage {
    pub(crate) body: String,
    pub(crate) subject: Option<String>,
    pub(crate) topic: Option<String>,
    pub(crate) group_id: Option<String>,
    pub(crate) deduplication_id: Option<String>,
    pub(crate) attributes: BTreeMap<String, AttributeValue>,
    pub(crate) protocols: BTreeMap<String, String>,
}

impl SnsMessage {
    /// A message with this body. An empty body fails the send.
    pub fn new(body: impl Into<String>) -> Self {
        Self {
            body: body.into(),
            ..Self::default()
        }
    }

    /// The body.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Send it as a transactional text message, which SNS delivers as reliably as it can, such
    /// as a one-time code. It sets `AWS.SNS.SMS.SMSType`, which overrides the account's
    /// `DefaultSMSType`. Without it or [`promotional`](Self::promotional), the account's applies.
    pub fn transactional(self) -> Self {
        self.attribute(SMS_TYPE, "Transactional")
    }

    /// Send it as a promotional text message, which SNS delivers at the lowest cost, such as
    /// marketing.
    pub fn promotional(self) -> Self {
        self.attribute(SMS_TYPE, "Promotional")
    }

    /// Show this sender ID, 3 to 11 letters, digits or hyphens with at least one letter, as the
    /// text message's sender, in the countries that support it. US numbers never show one.
    pub fn sender_id(self, sender_id: impl Into<String>) -> Self {
        self.attribute(SENDER_ID, sender_id.into())
    }

    /// Send the text message from this number of the account's, 5 to 14 digits with an optional
    /// leading `+`, such as a toll-free, 10DLC or short code.
    pub fn origination_number(self, number: impl Into<String>) -> Self {
        self.attribute(ORIGINATION_NUMBER, number.into())
    }

    /// Don't send the text message if it would cost more than this many US dollars.
    pub fn max_price(self, dollars: f64) -> Self {
        self.attribute(MAX_PRICE, dollars)
    }

    /// The entity ID, or principal entity ID, that India's TRAI gave you, for a text message to
    /// India.
    pub fn entity_id(self, id: impl Into<String>) -> Self {
        self.attribute(ENTITY_ID, id.into())
    }

    /// The template ID that India's TRAI gave the message's template, for a text message to India.
    pub fn template_id(self, id: impl Into<String>) -> Self {
        self.attribute(TEMPLATE_ID, id.into())
    }

    /// The subject email subscribers of a topic receive. It must be under 100 characters, on one
    /// line.
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Publish to this topic's ARN instead of the notifiable's route.
    pub fn topic(mut self, arn: impl Into<String>) -> Self {
        self.topic = Some(arn.into());
        self
    }

    /// The `MessageGroupId`, which a FIFO topic needs and keeps the messages of one group in
    /// order by. A standard topic passes it to SQS subscriptions, for fair queues.
    pub fn group_id(mut self, id: impl Into<String>) -> Self {
        self.group_id = Some(id.into());
        self
    }

    /// The `MessageDeduplicationId` of a message to a FIFO topic. Without one, the topic needs
    /// content-based deduplication.
    pub fn deduplication_id(mut self, id: impl Into<String>) -> Self {
        self.deduplication_id = Some(id.into());
        self
    }

    /// Add a message attribute, or replace the one of this name, such as one that subscription
    /// filter policies match. SNS's own options are attributes too, such as
    /// `AWS.SNS.MOBILE.APNS.PUSH_TYPE`.
    pub fn attribute(mut self, name: impl Into<String>, value: impl Into<AttributeValue>) -> Self {
        self.attributes.insert(name.into(), value.into());
        self
    }

    /// Send subscribers of this protocol, such as `email`, `sms` or `sqs`, or of this push
    /// platform, such as `APNS_VOIP`, this message instead of the body. The publish then has
    /// SNS's `json` message structure, with the body as its `default`.
    pub fn protocol(mut self, protocol: impl Into<String>, message: impl Into<String>) -> Self {
        self.protocols.insert(protocol.into(), message.into());
        self
    }

    /// The APNs payload that iOS and macOS devices registered with a production APNs platform
    /// application receive, such as `json!({"aps": {"alert": "Shipped", "badge": 1}})`.
    pub fn apns(self, payload: Value) -> Self {
        self.protocol("APNS", payload.to_string())
    }

    /// The APNs payload that devices registered with a sandbox APNs platform application receive.
    pub fn apns_sandbox(self, payload: Value) -> Self {
        self.protocol("APNS_SANDBOX", payload.to_string())
    }

    /// The Firebase Cloud Messaging payload, which SNS sends as `GCM`: an HTTP v1 message, as
    /// `json!({"fcmV1Message": {"message": {..}}})`, or a legacy one that SNS converts.
    pub fn fcm(self, payload: Value) -> Self {
        self.protocol("GCM", payload.to_string())
    }

    /// Whether the publish has the `json` message structure.
    pub(crate) fn is_json(&self) -> bool {
        !self.protocols.is_empty()
    }

    /// SNS's `Message`: the body, or with the `json` structure, an object of each protocol's
    /// message, with the body as `default` unless a `default` protocol replaces it.
    pub(crate) fn text(&self) -> String {
        if !self.is_json() {
            return self.body.clone();
        }
        let mut messages = BTreeMap::from([("default", self.body.as_str())]);
        messages.extend(
            self.protocols
                .iter()
                .map(|(key, text)| (key.as_str(), text.as_str())),
        );

        Value::from_iter(messages).to_string()
    }

    /// Check that the message suits where it goes: a FIFO topic needs a group ID.
    pub(crate) fn check_target(&self, target: &Target) -> Result<(), Error> {
        if let Target::Topic { arn, fifo: true } = target
            && self.group_id.is_none()
        {
            return Err(Error::MissingGroupId(arn.clone()));
        }

        Ok(())
    }

    /// Check what SNS would refuse, whatever the route.
    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.body.is_empty() {
            return Err(Error::EmptyBody);
        }
        if let Some(subject) = &self.subject
            && (subject.is_empty()
                || subject.chars().count() >= 100
                || subject.chars().any(char::is_control))
        {
            return Err(Error::InvalidSubject);
        }
        for (kind, id) in [
            ("message group ID", &self.group_id),
            ("deduplication ID", &self.deduplication_id),
        ] {
            if let Some(id) = id
                && !fifo_id(id)
            {
                return Err(Error::InvalidFifoId {
                    kind,
                    value: id.clone(),
                });
            }
        }
        if let Some(topic) = &self.topic {
            self.check_target(&Target::topic(topic)?)?;
        }
        for (name, value) in &self.attributes {
            check_name(name)?;
            check_attribute(name, value)?;
        }

        Ok(())
    }
}

impl From<&str> for SnsMessage {
    fn from(body: &str) -> Self {
        Self::new(body)
    }
}

impl From<String> for SnsMessage {
    fn from(body: String) -> Self {
        Self::new(body)
    }
}

/// 1 to 128 ASCII letters, digits and punctuation, as SNS takes group and deduplication IDs.
fn fifo_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte.is_ascii_punctuation())
}

/// Check the value of an SMS option, as SNS documents each, and that no value is empty.
fn check_attribute(name: &str, value: &AttributeValue) -> Result<(), Error> {
    let text = match value {
        AttributeValue::String(text) | AttributeValue::Number(text) => text.as_str(),
        AttributeValue::StringArray(_) => return Ok(()),
    };
    let invalid = |reason| -> Result<(), Error> {
        Err(Error::InvalidAttribute {
            name: name.to_owned(),
            reason,
        })
    };

    match name {
        SENDER_ID => {
            let valid = (3..=11).contains(&text.len())
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && text.bytes().any(|byte| byte.is_ascii_alphabetic());
            if !valid {
                return Err(Error::InvalidSenderId(text.to_owned()));
            }
        }
        ORIGINATION_NUMBER => {
            let digits = text.strip_prefix('+').unwrap_or(text);
            if !(5..=14).contains(&digits.len())
                || !digits.bytes().all(|byte| byte.is_ascii_digit())
            {
                return Err(Error::InvalidOriginationNumber(text.to_owned()));
            }
        }
        MAX_PRICE => {
            if !text
                .parse::<f64>()
                .is_ok_and(|price| price.is_finite() && price > 0.0)
            {
                return invalid("must be a positive number of US dollars");
            }
        }
        ENTITY_ID | TEMPLATE_ID => {
            if !(1..=50).contains(&text.chars().count()) {
                return invalid("must be 1 to 50 characters");
            }
        }
        _ if text.is_empty() => return invalid("can't be empty"),
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const FIFO: &str = "arn:aws:sns:eu-west-1:123456789012:orders.fifo";

    #[test]
    fn the_sms_options_are_snss_attributes() {
        let message = SnsMessage::new("Your code is 123456.")
            .promotional()
            .transactional()
            .sender_id("MyShop")
            .origination_number("+18445550100")
            .max_price(0.5)
            .entity_id("1101407360000017170")
            .template_id("1107161234567890123");

        assert_eq!(
            message.attributes,
            BTreeMap::from([
                (SMS_TYPE.into(), "Transactional".into()),
                (SENDER_ID.into(), "MyShop".into()),
                (ORIGINATION_NUMBER.into(), "+18445550100".into()),
                (MAX_PRICE.into(), AttributeValue::Number("0.5".into())),
                (ENTITY_ID.into(), "1101407360000017170".into()),
                (TEMPLATE_ID.into(), "1107161234567890123".into()),
            ])
        );
        assert_eq!(message.check(), Ok(()));
        assert_eq!(
            SnsMessage::new("Sale").promotional().attributes[SMS_TYPE],
            "Promotional".into()
        );
    }

    #[test]
    fn a_message_with_protocols_is_one_json_object_of_strings() {
        let message = SnsMessage::new("Shipped")
            .protocol(
                "email",
                "Your order shipped. Track it at https://example.com/42.",
            )
            .apns(json!({"aps": {"alert": "Shipped", "badge": 1}}))
            .fcm(json!({"fcmV1Message": {"message": {"notification": {"title": "Shipped"}}}}));

        assert!(message.is_json());
        let text: Value = serde_json::from_str(&message.text()).unwrap();
        assert_eq!(
            text,
            json!({
                "default": "Shipped",
                "email": "Your order shipped. Track it at https://example.com/42.",
                "APNS": r#"{"aps":{"alert":"Shipped","badge":1}}"#,
                "GCM": r#"{"fcmV1Message":{"message":{"notification":{"title":"Shipped"}}}}"#,
            })
        );

        let plain = SnsMessage::new("Shipped");
        assert!(!plain.is_json());
        assert_eq!(plain.text(), "Shipped");
        assert_eq!(
            SnsMessage::new("Shipped")
                .protocol("default", "Sent")
                .text(),
            r#"{"default":"Sent"}"#
        );
    }

    #[test]
    fn what_sns_would_refuse_is_named() {
        let check = |message: SnsMessage| message.check().unwrap_err();

        assert_eq!(check(SnsMessage::new("")), Error::EmptyBody);
        for subject in ["", "Two\nlines", &"s".repeat(100)] {
            assert_eq!(
                check(SnsMessage::new("Hi").subject(subject)),
                Error::InvalidSubject
            );
        }
        assert_eq!(
            SnsMessage::new("Hi").subject("s".repeat(99)).check(),
            Ok(())
        );
        for sender in ["AB", "TwelveChars1", "My Shop", "12345", "Shöp"] {
            assert_eq!(
                check(SnsMessage::new("Hi").sender_id(sender)),
                Error::InvalidSenderId(sender.into())
            );
        }
        for number in ["1234", "+123456789012345", "+1-844-555", "toll-free"] {
            assert_eq!(
                check(SnsMessage::new("Hi").origination_number(number)),
                Error::InvalidOriginationNumber(number.into())
            );
        }
        for price in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                check(SnsMessage::new("Hi").max_price(price)),
                Error::InvalidAttribute { name, .. } if name == MAX_PRICE
            ));
        }
        assert!(matches!(
            check(SnsMessage::new("Hi").template_id("t".repeat(51))),
            Error::InvalidAttribute { name, .. } if name == TEMPLATE_ID
        ));
        assert!(matches!(
            check(SnsMessage::new("Hi").attribute("order..id", 1)),
            Error::InvalidAttribute { name, .. } if name == "order..id"
        ));
        assert!(matches!(
            check(SnsMessage::new("Hi").attribute("store", "")),
            Error::InvalidAttribute { name, .. } if name == "store"
        ));
        assert_eq!(
            check(SnsMessage::new("Hi").group_id("orders 42")),
            Error::InvalidFifoId {
                kind: "message group ID",
                value: "orders 42".into()
            }
        );
        assert_eq!(
            check(SnsMessage::new("Hi").deduplication_id("d".repeat(129))),
            Error::InvalidFifoId {
                kind: "deduplication ID",
                value: "d".repeat(129)
            }
        );
    }

    #[test]
    fn a_fifo_topic_needs_a_group_id() {
        let fifo = Target::topic(FIFO).unwrap();

        assert_eq!(
            SnsMessage::new("Hi").check_target(&fifo),
            Err(Error::MissingGroupId(FIFO.into()))
        );
        assert_eq!(
            SnsMessage::new("Hi").topic(FIFO).check(),
            Err(Error::MissingGroupId(FIFO.into()))
        );
        assert_eq!(
            SnsMessage::new("Hi")
                .group_id("order-42")
                .check_target(&fifo),
            Ok(())
        );
        assert_eq!(
            SnsMessage::new("Hi").check_target(&Target::Phone("+15555550123".into())),
            Ok(())
        );
    }

    #[test]
    fn a_message_survives_the_queue() {
        let message = SnsMessage::new("Hi")
            .subject("Hello")
            .topic(FIFO)
            .group_id("g")
            .deduplication_id("d")
            .attribute("regions", vec!["eu", "us"])
            .apns(json!({"aps": {"alert": "Hi"}}));
        let queued = serde_json::to_string(&message).unwrap();

        assert_eq!(
            serde_json::from_str::<SnsMessage>(&queued).unwrap(),
            message
        );
        assert_eq!(
            serde_json::from_str::<SnsMessage>(r#"{"body":"Hi"}"#).unwrap(),
            SnsMessage::new("Hi")
        );
    }
}
