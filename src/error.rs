/// Why a message wasn't published. A send returns it inside a `laravel::Error`, so find it with
/// `error.downcast_ref::<laravel_sns_channel::Error>()`.
///
/// Every variant but [`Refused`](Self::Refused) is found before anything is sent. Returned from a
/// handler with `?`, `Refused` responds with a `502` and the others with a `500`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, laravel::errors::Status)]
#[status(500)]
#[non_exhaustive]
pub enum Error {
    /// The route is neither an ARN nor a phone number in E.164 form.
    #[error("`{0}` isn't a phone number in E.164 form, such as `+15555550123`.")]
    InvalidPhoneNumber(String),

    /// The route starts with `arn:` but isn't the ARN of an SNS topic or platform endpoint.
    #[error("`{0}` isn't the ARN of an Amazon SNS topic or platform endpoint.")]
    InvalidArn(String),

    /// [`SnsMessage::topic`](crate::SnsMessage::topic) was given an ARN that isn't a topic's.
    #[error("`{0}` isn't the ARN of an Amazon SNS topic.")]
    NotATopic(String),

    /// A publish to a FIFO topic has no [`group_id`](crate::SnsMessage::group_id).
    #[error("A message to the FIFO topic `{0}` needs a message group ID.")]
    MissingGroupId(String),

    /// The message's body is empty.
    #[error("An Amazon SNS message needs a body.")]
    EmptyBody,

    /// The subject is 100 characters or longer, or holds a line break or a control character.
    #[error("An Amazon SNS subject must be under 100 characters, on one line.")]
    InvalidSubject,

    /// The sender ID isn't 3 to 11 letters, digits or hyphens with at least one letter.
    #[error(
        "The sender ID `{0}` must be 3 to 11 letters, digits or hyphens, with at least one letter."
    )]
    InvalidSenderId(String),

    /// The origination number isn't 5 to 14 digits, with an optional leading `+`.
    #[error("The origination number `{0}` must be 5 to 14 digits, with an optional leading `+`.")]
    InvalidOriginationNumber(String),

    /// A message group ID or deduplication ID isn't 1 to 128 ASCII letters, digits or punctuation.
    #[error("The {kind} `{value}` must be 1 to 128 ASCII letters, digits or punctuation.")]
    InvalidFifoId {
        /// `message group ID` or `deduplication ID`.
        kind: &'static str,
        /// The ID as given.
        value: String,
    },

    /// A message attribute's name or value breaks SNS's rules. `reason` says which.
    #[error("The message attribute `{name}` {reason}.")]
    InvalidAttribute {
        /// The attribute's name.
        name: String,
        /// What's wrong, such as `must be 1 to 50 characters`.
        reason: &'static str,
    },

    /// Amazon SNS refused the publish. `code` is SNS's error code, such as `InvalidParameter`,
    /// `AuthorizationError`, `EndpointDisabled` or `Throttled`.
    #[error("Amazon SNS refused the message with HTTP {status}, {code}: {message}")]
    #[status(502)]
    Refused {
        /// The HTTP status of SNS's answer.
        status: u16,
        /// SNS's error code.
        code: String,
        /// SNS's error message.
        message: String,
    },
}
