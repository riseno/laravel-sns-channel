# laravel-sns-channel reference

Every public item is at the crate root, as `laravel_sns_channel::name`. The [README](../README.md) shows how to use them, and [docs.rs](https://docs.rs/laravel-sns-channel) has the full documentation.

- [Items](#items)
- [SMS options](#sms-options)
- [Routes](#routes)
- [What's sent](#whats-sent)
- [Checks](#checks)
- [Errors](#errors)
- [Queued deliveries](#queued-deliveries)
- [Configuration](#configuration)

## Items

| Item | What it does |
| --- | --- |
| `Sns` | The channel, named `sns`. A notification's `#[via(Sns)]` method returns its `SnsMessage`, or anything that converts into one, and the notifiable's `Receives<Sns>` returns its route, an `Option<String>` |
| `Sns::send(route: String, message: SnsMessage).await` | Publishes the message now, without a notification. The message's `topic` wins over `route` |
| `SnsMessage` | What the channel publishes. `From<&str>` and `From<String>` make a message of the text. Nothing is checked while it's built |
| `SnsMessage::new(body)` | A message with this body, which every protocol receives unless it has its own message |
| `body()` | The body |
| `subject(subject)` | The subject email subscribers of a topic receive |
| `topic(arn)` | Publishes to this topic's ARN instead of the notifiable's route |
| `group_id(id)` | The `MessageGroupId`, which a FIFO topic needs. A standard topic passes it to SQS subscriptions |
| `deduplication_id(id)` | The `MessageDeduplicationId` of a message to a FIFO topic. Without one, the topic needs content-based deduplication |
| `attribute(name, value: impl Into<AttributeValue>)` | Adds a message attribute, or replaces the one of this name |
| `protocol(protocol, message)` | Sends this message instead of the body to the subscribers of one protocol, such as `email`, `sms` or `sqs`, or of one push platform, such as `APNS_VOIP` |
| `apns(payload: Value)` | `protocol("APNS", payload)`, for an APNs platform application |
| `apns_sandbox(payload: Value)` | `protocol("APNS_SANDBOX", payload)`, for an APNs sandbox application |
| `fcm(payload: Value)` | `protocol("GCM", payload)`, for Firebase Cloud Messaging |
| `transactional()`, `promotional()`, `sender_id`, `origination_number`, `max_price`, `entity_id`, `template_id` | The [SMS options](#sms-options) |
| `AttributeValue` | A message attribute's value, with its SNS data type: `String(String)`, `Number(String)` or `StringArray(Vec<String>)` |
| `AttributeValue::from(..)` | `&str` and `String` become a `String`, `i32`, `i64`, `u32`, `u64` and `f64` a `Number`, and `Vec<&str>` and `Vec<String>` a `StringArray` |
| `Error` | Why a message wasn't published. See [Errors](#errors) |

`SnsMessage` and `AttributeValue` implement `Clone`, `PartialEq` and serde's `Serialize` and `Deserialize`.

## SMS options

Each option is a message attribute that SNS reads, and that overrides the account's default.

| Method | Attribute | Value |
| --- | --- | --- |
| `transactional()` | `AWS.SNS.SMS.SMSType` | `Transactional`: delivered as reliably as SNS can, for codes and alerts |
| `promotional()` | `AWS.SNS.SMS.SMSType` | `Promotional`: delivered at the lowest cost, for marketing |
| `sender_id(id)` | `AWS.SNS.SMS.SenderID` | The sender ID shown, where the country supports one, never in the US: 3 to 11 letters, digits or hyphens, with at least one letter |
| `origination_number(number)` | `AWS.MM.SMS.OriginationNumber` | One of the account's numbers to send from, such as a toll-free, 10DLC or short code: 5 to 14 digits, with an optional leading `+` |
| `max_price(dollars: f64)` | `AWS.SNS.SMS.MaxPrice` | The most the message may cost, a positive number of US dollars, sent as a `Number` |
| `entity_id(id)` | `AWS.MM.SMS.EntityId` | The entity ID that India's TRAI gave you, 1 to 50 characters |
| `template_id(id)` | `AWS.MM.SMS.TemplateId` | The template ID that India's TRAI gave the message's template, 1 to 50 characters |

## Routes

A route that starts with `arn:` is an ARN. Anything else is a phone number.

| Route | Form | Example | Sent as |
| --- | --- | --- | --- |
| Phone number | A `+` and 7 to 15 digits, the first not `0`. Spaces, dashes, dots and parentheses are dropped first | `+1 (555) 555-0123` | `PhoneNumber` |
| Topic | `arn:<partition>:sns:<region>:<account>:<name>`. The name is 1 to 256 letters, digits, `_` and `-`, and a FIFO topic's ends in `.fifo` | `arn:aws:sns:eu-west-1:123456789012:orders` | `TopicArn` |
| Platform endpoint | `arn:<partition>:sns:<region>:<account>:endpoint/<platform>/<application>/<id>` | `arn:aws:sns:eu-west-1:123456789012:endpoint/APNS/shop/5e3e9847` | `TargetArn` |

In an ARN, the partition starts with `aws`, such as `aws-cn`, the partition and region are lowercase letters, digits and `-`, and the account is 12 digits. `SnsMessage::topic` takes a topic's ARN only.

## What's sent

Each message is one SNS `Publish`.

| Parameter | From |
| --- | --- |
| `PhoneNumber`, `TopicArn` or `TargetArn` | The route, or the message's `topic` |
| `Message` | The body. With a message for any protocol, a JSON object of each protocol's message, with the body as `default` unless a `default` protocol replaces it |
| `MessageStructure` | `json`, when any protocol has its own message |
| `Subject` | `subject` |
| `MessageGroupId`, `MessageDeduplicationId` | `group_id`, `deduplication_id` |
| `MessageAttributes.entry.N.Name`, `.Value.DataType`, `.Value.StringValue` | Each attribute. A `StringArray` is sent as a JSON array |

## Checks

As the notification is built, and before `Sns::send` publishes, the message is checked:

- The body isn't empty.
- The subject is 1 to 99 characters, with no line break or other control character.
- The group and deduplication IDs are 1 to 128 ASCII letters, digits and punctuation.
- `topic` is a topic's ARN, and a FIFO topic's message has a group ID.
- Each attribute name is 1 to 256 letters, digits, `_`, `-` and `.`, with no `.` first, last or twice in a row. Names starting with `AWS.` pass.
- Each SMS option's value is as under [SMS options](#sms-options). Any other `String` or `Number` value isn't empty.

When the message is published, which for a queued notification is on the worker, the route is checked as under [Routes](#routes), and a message to a FIFO topic needs a group ID.

## Errors

`laravel_sns_channel::Error` is `#[non_exhaustive]`. A send returns it inside a `laravel::Error`, so find it with `error.downcast_ref::<laravel_sns_channel::Error>()`. Returned from a handler with `?`, `Refused` responds with a `502` and the others with a `500`.

| Variant | When |
| --- | --- |
| `InvalidPhoneNumber(String)` | The route is neither an ARN nor a phone number in E.164 form |
| `InvalidArn(String)` | The route or `topic` starts with `arn:` but isn't the ARN of an SNS topic or platform endpoint |
| `NotATopic(String)` | `topic` was given an ARN that isn't a topic's |
| `MissingGroupId(String)` | A message to a FIFO topic has no `group_id` |
| `EmptyBody` | The body is empty |
| `InvalidSubject` | The subject is empty, 100 characters or longer, or holds a line break or a control character |
| `InvalidSenderId(String)` | The sender ID isn't 3 to 11 letters, digits or hyphens with at least one letter |
| `InvalidOriginationNumber(String)` | The origination number isn't 5 to 14 digits, with an optional leading `+` |
| `InvalidFifoId { kind, value }` | A group ID or deduplication ID isn't 1 to 128 ASCII letters, digits or punctuation. `kind` is `message group ID` or `deduplication ID` |
| `InvalidAttribute { name, reason }` | An attribute's name or value breaks SNS's rules. `reason` says which, such as `must be 1 to 50 characters` |
| `Refused { status, code, message }` | SNS refused the publish, with its HTTP status, its error code, such as `InvalidParameter`, `AuthorizationError`, `EndpointDisabled` or `Throttled`, and its message |

When SNS can't be reached, or the AWS SDK fails before sending, such as without credentials, the error is the SDK's.

## Queued deliveries

- `notification::to(..).queue(..)` dispatches one delivery job for each notifiable, stored under the channel's name, `sns`. It goes on the default connection and queue unless `on_connection` and `on_queue` say otherwise.
- A job has three tries, 10 seconds and then a minute apart. Every error is tried again, SNS's refusal included.
- The job holds the route and the message, encrypted with the application key. A field that a message queued by an older version lacks takes its default.

## Configuration

The channel has no settings of its own. It publishes with `laravel_aws::sns()`, whose credentials, region and endpoint come from `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION` or `AWS_REGION`, and `AWS_ENDPOINT_URL`, as [laravel-aws's configuration](https://github.com/riseno/laravel-aws/blob/main/docs/api.md#configuration) says.
