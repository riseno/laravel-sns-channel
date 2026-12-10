use laravel::notification;
use laravel_aws::sns::error::{ProvideErrorMetadata, SdkError};

use crate::channels::target::Target;
use crate::{Error, SnsMessage};

/// The Amazon SNS notification channel.
///
/// Mark a notification's method with `#[via(Sns)]`, and implement
/// [`Receives<Sns>`](laravel::notification::Receives) on the notifiable to return its route: a
/// phone number in E.164 form, which receives a text message, or the ARN of a topic or a mobile
/// platform endpoint.
///
/// Publishing goes through `laravel_aws::sns()`, so register
/// [`AwsServiceProvider`](laravel_aws::AwsServiceProvider).
#[derive(Debug, Clone, Copy)]
pub struct Sns;

#[notification::channel(name = "sns")]
impl Sns {
    /// Publish `message` to `route` now, without a notification: a phone number, or a topic's or
    /// platform endpoint's ARN. The message's [`topic`](SnsMessage::topic) wins over `route`.
    ///
    /// ```no_run
    /// use laravel_sns_channel::{Sns, SnsMessage};
    ///
    /// # async fn example() -> laravel::Result<()> {
    /// Sns::send(
    ///     "arn:aws:sns:eu-west-1:123456789012:deploys".into(),
    ///     SnsMessage::new("api 1.4.2 is live.").subject("Deployed"),
    /// )
    /// .await?;
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] when the route or the message is invalid, or SNS refuses the
    /// message, and the AWS SDK's error when SNS can't be reached.
    pub async fn send(route: String, message: SnsMessage) -> laravel::Result<()> {
        let target = match &message.topic {
            Some(topic) => Target::topic(topic)?,
            None => Target::parse(&route)?,
        };
        message.check()?;
        message.check_target(&target)?;

        let mut publish = laravel_aws::sns()
            .await?
            .publish()
            .message(message.text())
            .set_subject(message.subject.clone())
            .set_message_group_id(message.group_id.clone())
            .set_message_deduplication_id(message.deduplication_id.clone());
        if message.is_json() {
            publish = publish.message_structure("json");
        }
        for (name, value) in &message.attributes {
            publish = publish.message_attributes(name, value.to_sdk()?);
        }
        publish = match target {
            Target::Phone(number) => publish.phone_number(number),
            Target::Topic { arn, .. } => publish.topic_arn(arn),
            Target::Endpoint(arn) => publish.target_arn(arn),
        };

        publish.send().await.map_err(|error| match error {
            SdkError::ServiceError(context) => Error::Refused {
                status: context.raw().status().as_u16(),
                code: context.err().code().unwrap_or("Unknown").to_owned(),
                message: context.err().message().unwrap_or_default().to_owned(),
            }
            .into(),
            error => laravel::Error::from(error),
        })?;

        Ok(())
    }

    fn check(message: &SnsMessage) -> laravel::Result<()> {
        Ok(message.check()?)
    }
}
