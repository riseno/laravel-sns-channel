//! An Amazon SNS notification channel for Laravel Rust, as laravel-notification-channels/aws-sns
//! is for PHP.
//!
//! [`Sns`] publishes the [`SnsMessage`] a notification builds to the notifiable's route: a phone
//! number, which receives a text message with the SMS options SNS takes, a topic's ARN, FIFO
//! topics included, or a mobile platform endpoint's ARN, with APNs and FCM payloads. A message
//! with a message for each protocol is published with SNS's `json` message structure.
//!
//! The channel publishes with laravel-aws's SNS client, so its credentials, region and endpoint
//! come from the application's AWS configuration, each publish is traced through Laravel's HTTP
//! client, and `client::fake()` answers it in tests. Numbers, ARNs and messages are checked
//! before anything is sent, and each problem, like SNS's refusal, is an [`Error`]. A queued
//! notification publishes from the queue, with the framework's retries.

mod channels;
mod error;
mod messages;

pub use channels::channel::Sns;
pub use error::Error;
pub use messages::attribute::AttributeValue;
pub use messages::message::SnsMessage;
