# laravel-sns-channel

An [Amazon SNS](https://aws.amazon.com/sns/) notification channel for [Laravel Rust](https://laravel.com/rust), the counterpart of [laravel-notification-channels/aws-sns](https://github.com/laravel-notification-channels/aws-sns) for PHP. A notification's SNS message goes to the notifiable's phone number as a text message, to a topic, FIFO topics included, or to a mobile platform endpoint as an APNs or FCM push. The channel publishes with [laravel-aws](https://github.com/riseno/laravel-aws)'s SNS client, so the credentials, region, endpoint and tracing are the application's AWS configuration, and `client::fake()` answers every publish in tests.

Requires Rust 1.99 or newer and `laravel-rust` 0.3.0:

```toml
laravel-sns-channel = "0.2"
laravel-aws = "0.2"
```

For `laravel-rust` 0.2, use `laravel-sns-channel = "0.1"` and `laravel-aws = "0.1"`.

The channel itself needs no provider, but the SNS client comes from laravel-aws's, so register that in `src/app.rs`:

```rust
.with_providers(|providers| {
    providers.add(laravel_aws::AwsServiceProvider);
})
```

## Setting it up on AWS

The application's credentials, from `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` or the AWS SDK's default chain, need `sns:Publish`. A text message to a phone number has no ARN, so it needs `sns:Publish` on `*`. Topics and platform endpoints can be listed one by one:

```json
{
  "Version": "2012-10-17",
  "Statement": [
    { "Effect": "Allow", "Action": "sns:Publish", "Resource": "*" }
  ]
}
```

The region is laravel-aws's, from `AWS_DEFAULT_REGION` or `AWS_REGION`. SNS publishes only to topics and endpoints in the client's region, and only some regions send text messages. `cargo run -- aws:whoami` shows which credentials the application ends up with, and LocalStack works with `AWS_ENDPOINT_URL=http://localhost:4566`, as [laravel-aws's README](https://github.com/riseno/laravel-aws#localstack) says.

Text messages need two more things in the SNS console, under **Mobile → Text messaging (SMS)**:

- **The SMS sandbox.** A new account sends text messages only to destination numbers verified in its sandbox, up to 10 of them. Add yours under **Sandbox destination phone numbers**, and request production access when you're ready to text anyone.
- **Origination identities.** What a recipient sees as the sender. Carriers in the US deliver only from a registered toll-free, 10DLC or short code number, which you buy and register in AWS End User Messaging SMS. Other countries show a sender ID, some only once it's registered. Without either, SNS picks a number of the account's, or shows `NOTICE`.

The account's defaults, such as `DefaultSMSType`, `DefaultSenderID` and the monthly spend limit, are under **Text messaging preferences**. A message's own options override them.

## Routing

A notifiable receives the channel by implementing `Receives<Sns>`, whose route is a string: a phone number in E.164 form, such as `+15555550123`, or the ARN of a topic or a platform endpoint. It's what `routeNotificationForSns` returns in PHP:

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

A route that starts with `arn:` is an ARN. Anything else is a phone number, which may be written with spaces, dashes, dots and parentheses, as `+1 (555) 555-0123`, and must otherwise be a `+` and 7 to 15 digits, as Laravel's own SMS channel takes it. An ARN must be an SNS topic's, `arn:aws:sns:<region>:<account>:<name>`, or a platform endpoint's, `arn:aws:sns:<region>:<account>:endpoint/<platform>/<application>/<id>`. Returning `None` skips the channel for that notifiable.

## Text messages

A notification's SNS method is marked `#[via(Sns)]` and returns an `SnsMessage`, or just the text:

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

| Method | SNS attribute | What it does |
| --- | --- | --- |
| `transactional()` | `AWS.SNS.SMS.SMSType` | Delivers it as reliably as SNS can, for codes and alerts |
| `promotional()` | `AWS.SNS.SMS.SMSType` | Delivers it at the lowest cost, for marketing |
| `sender_id(id)` | `AWS.SNS.SMS.SenderID` | The sender ID shown, 3 to 11 letters, digits or hyphens with a letter, where the country supports one |
| `origination_number(number)` | `AWS.MM.SMS.OriginationNumber` | One of the account's numbers to send from, 5 to 14 digits with an optional `+` |
| `max_price(dollars)` | `AWS.SNS.SMS.MaxPrice` | Don't send if it would cost more, in US dollars |
| `entity_id(id)` | `AWS.MM.SMS.EntityId` | The TRAI entity ID, for India |
| `template_id(id)` | `AWS.MM.SMS.TemplateId` | The TRAI template ID, for India |

Without `transactional()` or `promotional()`, the account's `DefaultSMSType` applies, from **Text messaging preferences**. The PHP package sends `Promotional` unless told otherwise. SNS splits a long text into parts of 160 GSM, 140 ASCII or 70 UCS-2 characters, up to 1,600 per publish.

## Topics

A notifiable whose route is a topic's ARN publishes to the topic, which delivers to each subscription. A message can also go to a topic whatever its notifiable's route, with `topic(arn)`:

```rust
SnsMessage::new(format!("Order #{} shipped.", self.order.id))
    .subject("Order shipped")
    .attribute("store", "eu-1")
    .attribute("total", 19.5)
    .attribute("tags", vec!["express", "gift"])
```

`subject` is the email subscribers' subject line, under 100 characters on one line. `attribute(name, value)` adds a message attribute, which subscription filter policies match: a string is a `String`, a number a `Number`, and a `Vec` of strings a `String.Array`. A name is letters, digits, `_`, `-` and `.`, as SNS requires.

A FIFO topic, whose name ends in `.fifo`, needs a message group ID, and a deduplication ID unless the topic has content-based deduplication:

```rust
SnsMessage::new("Order #42 shipped.")
    .group_id("order-42")
    .deduplication_id("order-42-shipped")
```

A message to a FIFO topic without `group_id` fails before it's sent. A standard topic passes a group ID to its SQS subscriptions, for fair queues.

### A message for each protocol

`protocol(name, text)` gives one protocol's subscribers their own message. The publish then has SNS's `json` message structure, with the body as the `default` that every other protocol receives:

```rust
SnsMessage::new("Order #42 shipped.")
    .protocol("email", "Your order #42 shipped. Track it at https://example.com/orders/42.")
    .protocol("sms", "#42 shipped")
```

SNS delivers message attributes to subscribers only with the plain structure, not with `json`.

## Mobile push

A notifiable whose route is a platform endpoint's ARN, from `CreatePlatformEndpoint` with the device's token, receives a push. `apns`, `apns_sandbox` and `fcm` set each platform's payload, which SNS takes as a JSON string inside the `json` structure:

```rust
use serde_json::json;

SnsMessage::new("Order #42 shipped.")
    .apns(json!({"aps": {"alert": "Order #42 shipped.", "badge": 1}}))
    .fcm(json!({"fcmV1Message": {"message": {"notification": {"title": "Order #42 shipped."}}}}))
    .attribute("AWS.SNS.MOBILE.APNS.PUSH_TYPE", "alert")
```

`apns` is for an APNs platform application, `apns_sandbox` for an APNs sandbox one, and `fcm` for Firebase, as SNS's `GCM` key: an FCM HTTP v1 message under `fcmV1Message`, or a legacy one, which SNS converts. Other platforms, such as `APNS_VOIP` or `ADM`, take their payload with `protocol("APNS_VOIP", payload.to_string())`. SNS's push options are attributes, such as `AWS.SNS.MOBILE.APNS.PUSH_TYPE`, `AWS.SNS.MOBILE.APNS.PRIORITY` and `AWS.SNS.MOBILE.FCM.TTL`. A topic with endpoints subscribed takes the same message.

## Sending without a notification

`Sns::send` publishes one message now, to a route:

```rust
use laravel_sns_channel::{Sns, SnsMessage};

Sns::send("arn:aws:sns:eu-west-1:123456789012:deploys".into(), SnsMessage::new("api 1.4.2 is live.")).await?;
```

For anything else SNS does, such as creating topics or platform endpoints, call `laravel_aws::sns().await?` directly.

## Queueing

`notification::to(&user).queue(LoginCode { code }).await?` queues one delivery job for each notifiable, which a worker runs, as for every package channel: on the default connection and queue unless `on_connection` and `on_queue` say otherwise, up to three attempts, 10 seconds and then a minute apart. The job holds the route and the message, encrypted with the application key, and a message queued by this version still runs after an upgrade adds options.

## Errors

A send that fails returns a `laravel::Error` holding a `laravel_sns_channel::Error`:

```rust
match error.downcast_ref::<laravel_sns_channel::Error>() {
    Some(laravel_sns_channel::Error::InvalidPhoneNumber(number)) => { /* ask the user for another */ }
    Some(laravel_sns_channel::Error::Refused { code, .. }) if code == "EndpointDisabled" => { /* delete the endpoint */ }
    _ => {}
}
```

`InvalidPhoneNumber`, `InvalidArn` and `NotATopic` name a bad route, and `EmptyBody`, `InvalidSubject`, `InvalidSenderId`, `InvalidOriginationNumber`, `InvalidFifoId`, `InvalidAttribute` and `MissingGroupId` a message SNS would refuse. The message's checks run as the notification is built, so a bad message fails in the code that sends or queues it, before anything is sent. The route's run when the message is published: for a queued notification, on the worker. `Refused { status, code, message }` is SNS's refusal, such as `InvalidParameter`, `AuthorizationError`, `EndpointDisabled` or `Throttled`. When SNS can't be reached, or the AWS SDK fails before sending, such as without credentials, the error is the SDK's.

## Testing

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

SNS takes a form, so `request.data()` holds each parameter, such as `TopicArn`, `Subject`, `MessageStructure` and `MessageAttributes.entry.1.Name`. A `400` with an `<ErrorResponse>` body fakes a refusal. Queue with `.on_connection("sync")` to run the delivery job at once.

### Against AWS

A real text message needs an AWS account with SNS in a region that sends SMS, credentials with `sns:Publish`, and, while the account is in the SMS sandbox, a destination number verified in it, which receives a code to confirm. Then send a notification to a notifiable whose route is that number. A topic needs `aws sns create-topic --name orders`, and a subscription that you can watch, such as an email or SQS one. A push needs a platform application with your APNs key or Firebase credentials, and an endpoint created from a real device's token.

## Not supported yet

- Binary message attributes. Strings, numbers and string arrays are.
- `PublishBatch`, which sends up to 10 messages to one topic in one request.
- Telling the worker that a refusal is final. A queued delivery that SNS refuses, such as with `InvalidParameter`, is tried three times, since laravel-rust 0.3.0 gives package channels no public way to fail a delivery for good.
- Checking that an ARN is in the client's region before publishing. SNS refuses it with `InvalidParameter`.
- Size checks. SNS refuses a message over the topic's maximum size, 256 KiB unless raised, and splits long text messages.
- Creating topics, subscriptions and platform endpoints. `laravel_aws::sns()` does.

## Testing the crate

The unit tests sit next to the code they test: the E.164 and ARN checks in `src/target.rs`, the attribute types and names in `src/attribute.rs`, and each SMS option, check and the `json` structure in `src/message.rs`. `tests/sns.rs` sends notifications through the framework to `client::fake()`, and checks the signed publish to `sns.eu-west-1.amazonaws.com`: a text message with each SMS attribute, a topic message with a subject and typed attributes, a FIFO one with its group and deduplication IDs, a `json` message for each protocol, a push to an endpoint with APNs and FCM payloads, a queued one through the `sync` connection, the fake's record of one, invalid routes and messages refused before anything is sent, and SNS's `InvalidParameter` as `Error::Refused`. No test calls AWS.

```sh
cargo test
```

## License

MIT. See [LICENSE](LICENSE).
