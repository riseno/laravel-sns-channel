//! The channel inside an application, publishing through laravel-aws's SNS client, which
//! `client::fake()` answers.

use std::collections::BTreeMap;

use laravel::http::client::{self, FakeResponse, HttpFake, Request};
use laravel::notification;
use laravel::notification::Receives;
use laravel::testing::prelude::*;
use laravel_aws::AwsServiceProvider;
use laravel_sns_channel::{Error, Sns, SnsMessage};
use serde_json::{Value, json};

const SNS: &str = "https://sns.eu-west-1.amazonaws.com/";
const TOPIC: &str = "arn:aws:sns:eu-west-1:123456789012:orders";
const FIFO: &str = "arn:aws:sns:eu-west-1:123456789012:orders.fifo";
const ENDPOINT: &str =
    "arn:aws:sns:eu-west-1:123456789012:endpoint/APNS/shop/5e3e9847-3183-3f18-a7e8-671c3a57d4b3";

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE")
        .with_env("AWS_SECRET_ACCESS_KEY", "test-secret")
        .with_env("AWS_DEFAULT_REGION", "eu-west-1")
        .with_env("AWS_ENDPOINT_URL", "null")
        .with_providers(|providers| {
            providers.add(AwsServiceProvider);
        })
        .create()
}

/// A notifiable with an SNS route, as a user's phone number or a team's topic would be.
struct Recipient(Option<&'static str>);

impl Receives<Sns> for Recipient {
    fn route(&self) -> Option<String> {
        self.0.map(str::to_owned)
    }
}

/// A notification that publishes the message it carries.
struct Publish(SnsMessage);

#[notification]
impl Publish {
    #[via(Sns)]
    fn sns(&self, _recipient: &Recipient) -> SnsMessage {
        self.0.clone()
    }
}

/// A notification as an application writes one, from its own data.
struct OrderShipped {
    order: u32,
}

#[notification]
impl OrderShipped {
    #[via(Sns)]
    fn sns(&self, _recipient: &Recipient) -> String {
        format!("Order #{} shipped.", self.order)
    }
}

/// SNS's answer to `Publish`.
fn published() -> FakeResponse {
    client::response().header("content-type", "text/xml").body(
        r#"<PublishResponse xmlns="http://sns.amazonaws.com/doc/2010-03-31/">
  <PublishResult><MessageId>567910cd-659e-55d4-8ccb-5aaf14679dc0</MessageId></PublishResult>
  <ResponseMetadata><RequestId>d74b8436-ae13-5ab4-a9ff-ce54dfea72a0</RequestId></ResponseMetadata>
</PublishResponse>"#,
    )
}

fn fake() -> HttpFake {
    client::fake()
        .with("sns.eu-west-1.amazonaws.com/*", published())
        .prevent_stray_requests()
}

/// The one request sent, a `Publish` to SNS in eu-west-1, signed with the test key.
fn publish(http: &HttpFake) -> Request {
    let [request] = <[Request; 1]>::try_from(http.sent()).expect("one request");
    let authorization = request.header("authorization").unwrap_or_default();

    assert_eq!(request.url(), SNS);
    assert!(
        authorization.starts_with("AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/")
            && authorization.contains("/eu-west-1/sns/aws4_request"),
        "{authorization}"
    );
    assert_eq!(request.data()["Action"], "Publish");

    request
}

/// The publish's parameters other than its message attributes.
fn parameters(request: &Request) -> BTreeMap<String, String> {
    let Value::Object(data) = request.data() else {
        panic!("a form");
    };

    data.into_iter()
        .filter(|(name, _)| !name.starts_with("MessageAttributes.") && name != "Version")
        .map(|(name, value)| (name, value.as_str().unwrap().to_owned()))
        .collect()
}

/// The publish's message attributes, as each name's data type and value.
fn attributes(request: &Request) -> BTreeMap<String, (String, String)> {
    let data = request.data();
    let mut attributes = BTreeMap::new();
    for entry in 1.. {
        let field = |field: &str| {
            data[format!("MessageAttributes.entry.{entry}.{field}").as_str()]
                .as_str()
                .map(str::to_owned)
        };
        let Some(name) = field("Name") else {
            break;
        };
        attributes.insert(
            name,
            (
                field("Value.DataType").unwrap(),
                field("Value.StringValue").unwrap(),
            ),
        );
    }

    attributes
}

fn pairs<const N: usize>(pairs: [(&str, &str); N]) -> BTreeMap<String, String> {
    pairs
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

#[laravel::test(app = app)]
async fn a_text_message_carries_each_sms_attribute() -> laravel::Result<()> {
    let http = fake();

    let message = SnsMessage::new("Your code is 123456.")
        .transactional()
        .sender_id("MyShop")
        .origination_number("+18445550100")
        .max_price(0.05)
        .entity_id("1101407360000017170")
        .template_id("1107161234567890123")
        .attribute("purpose", "login");
    notification::to(&Recipient(Some("+1 (555) 555-0123")))
        .send(Publish(message))
        .await?;

    let request = publish(&http);
    assert_eq!(
        parameters(&request),
        pairs([
            ("Action", "Publish"),
            ("PhoneNumber", "+15555550123"),
            ("Message", "Your code is 123456."),
        ])
    );
    let string = |value: &str| ("String".to_owned(), value.to_owned());
    assert_eq!(
        attributes(&request),
        BTreeMap::from([
            ("AWS.SNS.SMS.SMSType".into(), string("Transactional")),
            ("AWS.SNS.SMS.SenderID".into(), string("MyShop")),
            (
                "AWS.SNS.SMS.MaxPrice".into(),
                ("Number".into(), "0.05".into())
            ),
            (
                "AWS.MM.SMS.OriginationNumber".into(),
                string("+18445550100")
            ),
            ("AWS.MM.SMS.EntityId".into(), string("1101407360000017170")),
            (
                "AWS.MM.SMS.TemplateId".into(),
                string("1107161234567890123")
            ),
            ("purpose".into(), string("login")),
        ])
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn a_notification_publishes_to_the_notifiables_route() -> laravel::Result<()> {
    let http = fake();

    notification::to(&Recipient(Some("+15555550123")))
        .send(OrderShipped { order: 42 })
        .await?;

    let request = publish(&http);
    assert_eq!(request.data()["PhoneNumber"], "+15555550123");
    assert_eq!(request.data()["Message"], "Order #42 shipped.");
    assert_eq!(attributes(&request), BTreeMap::new());

    Ok(())
}

#[laravel::test(app = app)]
async fn a_topic_message_has_its_subject_and_typed_attributes() -> laravel::Result<()> {
    let http = fake();

    let message = SnsMessage::new("Order #42 shipped.")
        .subject("Order shipped")
        .attribute("order", 42)
        .attribute("total", 19.5)
        .attribute("regions", vec!["eu", "us"]);
    notification::to(&Recipient(Some(TOPIC)))
        .send(Publish(message))
        .await?;

    let request = publish(&http);
    assert_eq!(
        parameters(&request),
        pairs([
            ("Action", "Publish"),
            ("TopicArn", TOPIC),
            ("Subject", "Order shipped"),
            ("Message", "Order #42 shipped."),
        ])
    );
    assert_eq!(
        attributes(&request),
        BTreeMap::from([
            ("order".into(), ("Number".into(), "42".into())),
            ("total".into(), ("Number".into(), "19.5".into())),
            (
                "regions".into(),
                ("String.Array".into(), r#"["eu","us"]"#.into())
            ),
        ])
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn a_fifo_topic_message_carries_its_group_and_deduplication_ids() -> laravel::Result<()> {
    let http = fake();

    let message = SnsMessage::new("Order #42 shipped.")
        .group_id("order-42")
        .deduplication_id("shipped-42");
    notification::to(&Recipient(Some(FIFO)))
        .send(Publish(message))
        .await?;

    assert_eq!(
        parameters(&publish(&http)),
        pairs([
            ("Action", "Publish"),
            ("TopicArn", FIFO),
            ("MessageGroupId", "order-42"),
            ("MessageDeduplicationId", "shipped-42"),
            ("Message", "Order #42 shipped."),
        ])
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn a_fifo_topic_message_without_a_group_id_is_never_sent(_app: Application) {
    let http = fake();

    let error = notification::to(&Recipient(Some(FIFO)))
        .send(Publish(SnsMessage::new("Order #42 shipped.")))
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::MissingGroupId(FIFO.into()))
    );

    // The message's own topic is checked as the notification is built, queued or not.
    let error = notification::to(&Recipient(Some("+15555550123")))
        .queue(Publish(SnsMessage::new("Order #42 shipped.").topic(FIFO)))
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::MissingGroupId(FIFO.into()))
    );

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_messages_topic_wins_over_the_route() -> laravel::Result<()> {
    let http = fake();

    notification::to(&Recipient(Some("+15555550123")))
        .send(Publish(SnsMessage::new("Order #42 shipped.").topic(TOPIC)))
        .await?;

    let request = publish(&http);
    assert_eq!(request.data()["TopicArn"], TOPIC);
    assert_eq!(request.data()["PhoneNumber"], Value::Null);

    Ok(())
}

#[laravel::test(app = app)]
async fn a_message_for_each_protocol_has_the_json_structure() -> laravel::Result<()> {
    let http = fake();

    let message = SnsMessage::new("Order #42 shipped.")
        .protocol(
            "email",
            "Your order #42 shipped. Track it at https://example.com/42.",
        )
        .protocol("sms", "#42 shipped");
    notification::to(&Recipient(Some(TOPIC)))
        .send(Publish(message))
        .await?;

    let request = publish(&http);
    assert_eq!(request.data()["MessageStructure"], "json");
    let message: Value = serde_json::from_str(request.data()["Message"].as_str().unwrap())?;
    assert_eq!(
        message,
        json!({
            "default": "Order #42 shipped.",
            "email": "Your order #42 shipped. Track it at https://example.com/42.",
            "sms": "#42 shipped",
        })
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn a_push_goes_to_the_endpoint_with_each_platforms_payload() -> laravel::Result<()> {
    let http = fake();

    let message = SnsMessage::new("Order #42 shipped.")
        .apns(json!({"aps": {"alert": "Order #42 shipped.", "badge": 1}}))
        .apns_sandbox(json!({"aps": {"alert": "Order #42 shipped."}}))
        .fcm(
            json!({"fcmV1Message": {"message": {"notification": {"title": "Order #42 shipped."}}}}),
        )
        .attribute("AWS.SNS.MOBILE.APNS.PUSH_TYPE", "alert");
    notification::to(&Recipient(Some(ENDPOINT)))
        .send(Publish(message))
        .await?;

    let request = publish(&http);
    assert_eq!(request.data()["TargetArn"], ENDPOINT);
    assert_eq!(request.data()["MessageStructure"], "json");
    let message: BTreeMap<String, String> =
        serde_json::from_str(request.data()["Message"].as_str().unwrap())?;
    let payload = |platform: &str| serde_json::from_str::<Value>(&message[platform]).unwrap();
    assert_eq!(message["default"], "Order #42 shipped.");
    assert_eq!(payload("APNS")["aps"]["badge"], 1);
    assert_eq!(
        payload("APNS_SANDBOX")["aps"]["alert"],
        "Order #42 shipped."
    );
    assert_eq!(
        payload("GCM")["fcmV1Message"]["message"]["notification"]["title"],
        "Order #42 shipped."
    );
    assert_eq!(
        attributes(&request)["AWS.SNS.MOBILE.APNS.PUSH_TYPE"],
        ("String".into(), "alert".into())
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn invalid_numbers_and_arns_fail_with_typed_errors(_app: Application) {
    let http = fake();

    for (route, expected) in [
        ("555-0123", Error::InvalidPhoneNumber("555-0123".into())),
        (
            "+1555555012x",
            Error::InvalidPhoneNumber("+1555555012x".into()),
        ),
        (
            "arn:aws:sqs:eu-west-1:123456789012:orders",
            Error::InvalidArn("arn:aws:sqs:eu-west-1:123456789012:orders".into()),
        ),
        (
            "arn:aws:sns:eu-west-1:123456789012:app/APNS/shop",
            Error::InvalidArn("arn:aws:sns:eu-west-1:123456789012:app/APNS/shop".into()),
        ),
    ] {
        let error = notification::to(&Recipient(Some(route)))
            .send(OrderShipped { order: 42 })
            .await
            .unwrap_err();
        assert_eq!(error.downcast_ref::<Error>(), Some(&expected), "{route}");
    }

    let error = Sns::send(TOPIC.into(), SnsMessage::new("Hi").topic(ENDPOINT))
        .await
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::NotATopic(ENDPOINT.into()))
    );

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_message_sns_would_refuse_fails_before_it_is_sent_or_queued(_app: Application) {
    let http = fake();
    let refused = || Publish(SnsMessage::new("Hi").sender_id("My Shop"));

    let sent = notification::to(&Recipient(Some("+15555550123")))
        .send(refused())
        .await
        .unwrap_err();
    let queued = notification::to(&Recipient(Some("+15555550123")))
        .queue(refused())
        .on_connection("sync")
        .await
        .unwrap_err();

    for error in [sent, queued] {
        assert_eq!(
            error.downcast_ref::<Error>(),
            Some(&Error::InvalidSenderId("My Shop".into()))
        );
    }
    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_notifiable_without_a_route_is_skipped() -> laravel::Result<()> {
    let http = fake();

    notification::to(&Recipient(None))
        .send(OrderShipped { order: 42 })
        .await?;

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app)]
async fn a_queued_notification_publishes_from_the_queue() -> laravel::Result<()> {
    let http = fake();

    // The `sync` connection runs the delivery job at once, from the encrypted route and message
    // that a worker would read.
    notification::to(&Recipient(Some(TOPIC)))
        .queue(Publish(
            SnsMessage::new("Order #42 shipped.")
                .subject("Order shipped")
                .attribute("order", 42),
        ))
        .on_connection("sync")
        .await?;

    let request = publish(&http);
    assert_eq!(request.data()["TopicArn"], TOPIC);
    assert_eq!(request.data()["Subject"], "Order shipped");
    assert_eq!(
        attributes(&request)["order"],
        ("Number".into(), "42".into())
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn the_notification_fake_records_the_message() -> laravel::Result<()> {
    let notifications = notification::fake();
    let http = fake();

    notification::to(&Recipient(Some("+15555550123")))
        .queue(OrderShipped { order: 42 })
        .await?;

    notifications.assert_sent_where::<OrderShipped>(|sent| {
        sent.queued()
            && sent.message::<Sns>() == Some(&SnsMessage::new("Order #42 shipped."))
            && sent
                .message::<Sns>()
                .is_some_and(|message| message.body().contains("#42"))
    });
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app)]
async fn snss_refusal_is_a_typed_error(_app: Application) {
    let _http = client::fake()
        .with(
            "sns.eu-west-1.amazonaws.com/*",
            client::response()
                .status(400)
                .header("content-type", "text/xml")
                .body(
                    r#"<ErrorResponse xmlns="http://sns.amazonaws.com/doc/2010-03-31/">
  <Error>
    <Type>Sender</Type>
    <Code>InvalidParameter</Code>
    <Message>Invalid parameter: PhoneNumber Reason: +15555550123 is not valid to publish to</Message>
  </Error>
  <RequestId>f3aa8f5e-2e1b-5b2f-8b4a-6b8a0d1d4e7c</RequestId>
</ErrorResponse>"#,
                ),
        )
        .prevent_stray_requests();

    let error = notification::to(&Recipient(Some("+15555550123")))
        .send(OrderShipped { order: 42 })
        .await
        .unwrap_err();

    assert_eq!(
        error.downcast_ref::<Error>(),
        Some(&Error::Refused {
            status: 400,
            code: "InvalidParameter".into(),
            message:
                "Invalid parameter: PhoneNumber Reason: +15555550123 is not valid to publish to"
                    .into(),
        })
    );
    assert_eq!(error.status(), 502);
}
