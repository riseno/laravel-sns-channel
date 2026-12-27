# laravel-sns-channel

An [Amazon SNS](https://aws.amazon.com/sns/) notification channel for [Laravel Rust](https://laravel.com/rust): text messages, topics and mobile push, as [laravel-notification-channels/aws-sns](https://github.com/laravel-notification-channels/aws-sns) does for PHP.

## Why

Laravel Rust's own SMS channel sends through Telnyx. This channel sends notifications through Amazon SNS instead, to a phone, a topic or a device, with the credentials, region and tracing that [laravel-aws](https://github.com/riseno/laravel-aws) already gives the application.

## Requirements

Rust 1.99 or newer, `laravel-rust` 0.7.0 and `laravel-aws` 0.5. For `laravel-rust` 0.5, use `laravel-sns-channel = "0.4"` and `laravel-aws = "0.4"`; for 0.4, use `laravel-sns-channel = "0.3"` and `laravel-aws = "0.3"`; for 0.3, use `"0.2"` and `"0.2"`; for 0.2, use `"0.1"` and `"0.1"`.

## Install

```toml
laravel-sns-channel = "0.5"
laravel-aws = "0.5"
```

## At a glance

```rust
use laravel::notification;
use laravel::notification::Receives;
use laravel_sns_channel::{Sns, SnsMessage};

// src/app.rs: the channel publishes with laravel-aws's SNS client.
providers.add(laravel_aws::AwsServiceProvider);

// Where a notifiable receives it: a phone number, or a topic's or platform endpoint's ARN.
impl Receives<Sns> for User {
    fn route(&self) -> Option<String> { self.phone.clone() }
}

// A notification's text message, then sending it.
#[via(Sns)]
fn sns(&self, _user: &User) -> SnsMessage {
    SnsMessage::new(format!("Your code is {}.", self.code)).transactional().sender_id("MyShop")
}
notification::to(&user).send(LoginCode { code }).await?;

// Topics, FIFO topics and pushes.
SnsMessage::new("Order #42 shipped.").subject("Order shipped").attribute("store", "eu-1")
SnsMessage::new("Order #42 shipped.").group_id("order-42").deduplication_id("order-42-shipped")
SnsMessage::new("Order #42 shipped.").apns(json!({"aps": {"alert": "Order #42 shipped."}}))

// Without a notification.
Sns::send("arn:aws:sns:eu-west-1:123456789012:deploys".into(), SnsMessage::new("api 1.4.2 is live.")).await?;
```

Every method, check and error is in [docs/api.md](docs/api.md), and on [docs.rs](https://docs.rs/laravel-sns-channel).

## Contents

- [Setting up](#setting-up)
- [Routing notifications](#routing-notifications)
- [Sending text messages](#sending-text-messages)
- [Publishing to topics](#publishing-to-topics)
- [Sending mobile pushes](#sending-mobile-pushes)
- [Sending without a notification](#sending-without-a-notification)
- [Queueing](#queueing)
- [Handling errors](#handling-errors)
- [Testing your app](#testing-your-app)
- [Limits](#limits)
- [Testing the crate](#testing-the-crate)

## Setting up

The channel needs no provider of its own, but it publishes with laravel-aws's SNS client, so register laravel-aws's:

```rust
// src/app.rs
.with_providers(|providers| {
    providers.add(laravel_aws::AwsServiceProvider);
})
```

- **Credentials.** laravel-aws's, from `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` or the AWS SDK's default chain. `cargo run -- aws:whoami` shows which ones the application ends up with.
- **Permission.** They need `sns:Publish`. A text message has no ARN, so it needs `sns:Publish` on `*`. Topics and platform endpoints can be listed one by one instead:

  ```json
  {
    "Version": "2012-10-17",
    "Statement": [
      { "Effect": "Allow", "Action": "sns:Publish", "Resource": "*" }
    ]
  }
  ```

- **Region.** laravel-aws's, from `AWS_DEFAULT_REGION` or `AWS_REGION`. SNS publishes only to topics and endpoints in the client's region, and only some regions send text messages.
- **LocalStack.** Set `AWS_ENDPOINT_URL=http://localhost:4566`, as [laravel-aws's README](https://github.com/riseno/laravel-aws#localstack) says.

Text messages also need the SNS console, under **Mobile → Text messaging (SMS)**:

- **The SMS sandbox.** A new account texts only the numbers verified in its sandbox, up to 10. Add yours under **Sandbox destination phone numbers**, and request production access when you're ready to text anyone.
- **Origination identities.** What a recipient sees as the sender. US carriers deliver only from a registered toll-free, 10DLC or short code number, which you buy and register in AWS End User Messaging SMS. Other countries show a sender ID, some only once it's registered. Without either, SNS picks one of the account's numbers, or shows `NOTICE`.
- **Text messaging preferences.** The account's defaults, such as `DefaultSMSType`, `DefaultSenderID` and the monthly spend limit. A message's own options override them.

## Routing notifications

A notifiable says where it receives SNS messages by implementing `Receives<Sns>`, as `routeNotificationForSns` does in PHP:

```rust
use laravel::notification::Receives;
use laravel_sns_channel::Sns;

impl Receives<Sns> for User {
    fn route(&self) -> Option<String> {
        self.phone.clone()
    }
}

impl Receives<Sns> for Team {
    fn route(&self) -> Option<String> {
        self.sns_topic_arn.clone()
    }
}
```

- A route that starts with `arn:` is the ARN of a topic or a platform endpoint.
- Anything else is a phone number in E.164 form, such as `+15555550123`. It may be written with spaces, dashes, dots and parentheses, as `+1 (555) 555-0123`.
- `None` skips the channel for that notifiable.
- [Routes](docs/api.md#routes) has the exact formats.

## Sending text messages

Mark a notification's method `#[via(Sns)]`, and return an `SnsMessage`, or just the text:

```rust
use laravel::notification;
use laravel_sns_channel::{Sns, SnsMessage};

#[notification]
impl LoginCode {
    #[via(Sns)]
    fn sns(&self, _user: &User) -> SnsMessage {
        SnsMessage::new(format!("Your code is {}.", self.code))
            .transactional()
            .sender_id("MyShop")
    }
}

#[notification]
impl OrderShipped {
    #[via(Sns)]
    fn sns(&self, _user: &User) -> String {
        format!("Order #{} shipped.", self.order.id)
    }
}
```

```rust
notification::to(&user).send(LoginCode { code }).await?;
```

- SNS's SMS options are methods: `transactional()` or `promotional()`, `sender_id`, `origination_number`, `max_price`, `entity_id` and `template_id`. [SMS options](docs/api.md#sms-options) has each one's attribute and rules.
- Without `transactional()` or `promotional()`, the account's `DefaultSMSType` applies. The PHP package sends `Promotional` unless told otherwise.
- SNS splits a long text into parts of 160 GSM, 140 ASCII or 70 UCS-2 characters, up to 1,600 characters per publish.

## Publishing to topics

A notifiable whose route is a topic's ARN publishes to the topic, which delivers to each subscription. `topic(arn)` sends a message to a topic whatever the notifiable's route.

```rust
SnsMessage::new("Order #42 shipped.")
    .subject("Order shipped")
    .attribute("store", "eu-1")
    .attribute("total", 19.5)
    .attribute("tags", vec!["express", "gift"])
```

- `subject` is the email subscribers' subject line, under 100 characters on one line.
- `attribute(name, value)` adds a message attribute, which subscription filter policies match. A string is a `String`, a number a `Number`, and a `Vec` of strings a `String.Array`.

A FIFO topic, whose name ends in `.fifo`, needs a message group ID, and a deduplication ID unless the topic has content-based deduplication:

```rust
SnsMessage::new("Order #42 shipped.")
    .group_id("order-42")
    .deduplication_id("order-42-shipped")
```

- A message to a FIFO topic without `group_id` fails before it's sent.
- A standard topic passes a group ID on to its SQS subscriptions, for fair queues.

`protocol(name, text)` gives one protocol's subscribers their own message:

```rust
SnsMessage::new("Order #42 shipped.")
    .protocol("email", "Your order #42 shipped. Track it at https://example.com/orders/42.")
    .protocol("sms", "#42 shipped")
```

- The publish then has SNS's `json` message structure, with the body as the `default` that every other protocol receives.
- SNS delivers message attributes to subscribers only with the plain structure, not with `json`.

## Sending mobile pushes

A notifiable whose route is a platform endpoint's ARN, from `CreatePlatformEndpoint` with the device's token, receives a push:

```rust
use serde_json::json;

SnsMessage::new("Order #42 shipped.")
    .apns(json!({"aps": {"alert": "Order #42 shipped.", "badge": 1}}))
    .fcm(json!({"fcmV1Message": {"message": {"notification": {"title": "Order #42 shipped."}}}}))
    .attribute("AWS.SNS.MOBILE.APNS.PUSH_TYPE", "alert")
```

- `apns` is for an APNs platform application, `apns_sandbox` for an APNs sandbox one, and `fcm` for Firebase, as SNS's `GCM` key: an FCM HTTP v1 message under `fcmV1Message`, or a legacy one, which SNS converts.
- Other platforms, such as `APNS_VOIP` or `ADM`, take their payload with `protocol("APNS_VOIP", payload.to_string())`.
- SNS's push options are attributes, such as `AWS.SNS.MOBILE.APNS.PUSH_TYPE`, `AWS.SNS.MOBILE.APNS.PRIORITY` and `AWS.SNS.MOBILE.FCM.TTL`.
- A topic with endpoints subscribed takes the same message.

## Sending without a notification

`Sns::send` publishes one message now, to a route:

```rust
use laravel_sns_channel::{Sns, SnsMessage};

Sns::send(
    "arn:aws:sns:eu-west-1:123456789012:deploys".into(),
    SnsMessage::new("api 1.4.2 is live.").subject("Deployed"),
)
.await?;
```

The message's `topic` wins over the route. For anything else SNS does, such as creating topics or platform endpoints, call `laravel_aws::sns().await?` directly.

## Queueing

Queue a notification to publish it from a worker instead:

```rust
notification::to(&user).queue(LoginCode { code }).await?;
```

- Each notifiable gets one delivery job, on the default connection and queue unless `on_connection` and `on_queue` say otherwise.
- A job has three tries, 10 seconds and then a minute apart. [Queued deliveries](docs/api.md#queued-deliveries) has the rest.

## Handling errors

A send that fails returns a `laravel::Error` holding a `laravel_sns_channel::Error`, so you can act on a bad number or a disabled endpoint:

```rust
match error.downcast_ref::<laravel_sns_channel::Error>() {
    Some(laravel_sns_channel::Error::InvalidPhoneNumber(number)) => { /* ask the user for another */ }
    Some(laravel_sns_channel::Error::Refused { code, .. }) if code == "EndpointDisabled" => { /* delete the endpoint */ }
    _ => {}
}
```

- The message is checked as the notification is built, so a message SNS would refuse fails in the code that sends or queues it, before anything is sent.
- The route is checked when the message is published: for a queued notification, on the worker.
- `Refused { status, code, message }` is SNS's refusal, with SNS's error code.
- When SNS can't be reached, or the AWS SDK fails before sending, such as without credentials, the error is the SDK's.
- [Errors](docs/api.md#errors) lists every variant.

## Testing your app

`notification::fake()` records notifications without publishing them, and `sent.message::<Sns>()` is the message built:

```rust
use laravel::notification;
use laravel_sns_channel::{Sns, SnsMessage};

let notifications = notification::fake();

// ... the code that notifies the user ...

notifications.assert_sent_to_where::<OrderShipped>(&user, |sent| {
    sent.message::<Sns>() == Some(&SnsMessage::new("Order #42 shipped."))
});
```

To test the publish itself, fake SNS with `client::fake()`, which answers every request laravel-aws sends. The application needs a region and a key, which signs but is never checked:

```rust
use laravel::http::client;
use laravel::testing::prelude::*;

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE")
        .with_env("AWS_SECRET_ACCESS_KEY", "test-secret")
        .with_env("AWS_DEFAULT_REGION", "eu-west-1")
        .with_providers(|providers| {
            providers.add(laravel_aws::AwsServiceProvider);
        })
        .create()
}

#[laravel::test(app = app)]
async fn the_code_is_texted() -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "sns.eu-west-1.amazonaws.com/*",
            client::response().header("content-type", "text/xml").body(
                "<PublishResponse><PublishResult><MessageId>1</MessageId></PublishResult></PublishResponse>",
            ),
        )
        .prevent_stray_requests();

    // ... the code that sends LoginCode ...

    http.assert_sent(|request| {
        request.data()["PhoneNumber"] == "+15555550123" && request.data()["Message"] == "Your code is 123456."
    });

    Ok(())
}
```

- SNS takes a form, so `request.data()` holds each parameter, such as `TopicArn`, `Subject` and `MessageAttributes.entry.1.Name`. [What's sent](docs/api.md#whats-sent) lists them.
- A `400` with an `<ErrorResponse>` body fakes a refusal.
- Queue with `.on_connection("sync")` to run the delivery job at once.
- **Against AWS.** A real text message needs SNS in a region that sends SMS, and, while the account is in the SMS sandbox, a destination number verified in it. A topic needs `aws sns create-topic --name orders` and a subscription you can watch, such as an email or SQS one. A push needs a platform application with your APNs key or Firebase credentials, and an endpoint created from a real device's token.

## Limits

Not supported yet:

- Binary message attributes. Strings, numbers and string arrays are.
- `PublishBatch`, which sends up to 10 messages to one topic in one request.
- Failing a delivery for good. A queued delivery that SNS refuses, such as with `InvalidParameter`, is tried three times: the channel doesn't mark it as a `laravel::queue::Refused`, which would fail it for good.
- Checking that an ARN is in the client's region. SNS refuses it with `InvalidParameter`.
- Size checks. SNS refuses a message over the topic's maximum size, 256 KiB unless raised, and splits long text messages.
- Creating topics, subscriptions and platform endpoints. `laravel_aws::sns()` does that.

## Testing the crate

Unit tests sit next to the code they test. `tests/sns.rs` sends notifications through the framework to `client::fake()` and checks each signed publish to `sns.eu-west-1.amazonaws.com`. No test calls AWS.

```sh
cargo test
```

## License

MIT. See [LICENSE](LICENSE).
