//! Errors returned by the client.

use std::fmt;
use std::io;
use std::time::Duration;

/// The error type of the Balíkobot client.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Arguments rejected locally before any network call.
    InvalidRequest,
    /// A permanent refusal of the request or of the supplied data.
    Rejected,
    /// The provider is temporarily unavailable or the request never left the
    /// client. A retry can succeed.
    Unavailable {
        /// The provider retry hint, when it sent one.
        retry_after: Option<Duration>,
    },
    /// A documented "no data yet" answer.
    NotFound,
    /// A mutating call may have reached the provider. Reconcile the result by
    /// external reference before any retry.
    Ambiguous,
    /// The carrier reported an error for the requested `eid` during `ADD`, so
    /// the package may exist. Reconcile the result by external reference
    /// before any retry. It counts as ambiguous through [`Error::is_ambiguous`].
    CarrierOutage,
    /// A provider answer that violates the protocol.
    InvalidResponse,
    /// An invalid client configuration.
    Config(String),
    /// An invalid value passed to a code constructor. `kind` names the code
    /// family, for example `"carrier"`.
    InvalidCode {
        /// The code family, one of `"carrier"`, `"currency"`, or `"country"`.
        kind: &'static str,
        /// The rejected value.
        value: String,
    },
    /// The destination writer failed while the client streamed a body into
    /// it. The client wrote nothing else after the failure, so the writer
    /// owns the partial output.
    Write {
        /// The `std::io::ErrorKind` the writer reported.
        kind: io::ErrorKind,
        /// The message of the writer error.
        message: String,
    },
}

impl Error {
    /// Returns the provider retry hint of an [`Error::Unavailable`], if any.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Unavailable { retry_after } => *retry_after,
            _ => None,
        }
    }

    /// Reports whether the call may have reached the provider and the result
    /// must be reconciled before a retry. It covers [`Error::Ambiguous`] and
    /// [`Error::CarrierOutage`].
    pub fn is_ambiguous(&self) -> bool {
        matches!(self, Self::Ambiguous | Self::CarrierOutage)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest => f.write_str("balikobot: invalid request"),
            Self::Rejected => f.write_str("balikobot: provider permanently rejected the request"),
            Self::Unavailable { retry_after: None } => {
                f.write_str("balikobot: temporarily unavailable")
            }
            Self::Unavailable {
                retry_after: Some(hint),
            } => write!(
                f,
                "balikobot: temporarily unavailable (retry after {hint:?})"
            ),
            Self::NotFound => f.write_str("balikobot: resource not found"),
            Self::Ambiguous => f.write_str("balikobot: request outcome is unknown"),
            Self::CarrierOutage => f.write_str("balikobot: carrier reported an error during ADD"),
            Self::InvalidResponse => f.write_str("balikobot: invalid provider response"),
            Self::Config(message) => write!(f, "balikobot: invalid configuration: {message}"),
            Self::InvalidCode { kind, value } => {
                write!(f, "balikobot: invalid {kind} code: {value}")
            }
            Self::Write { message, .. } => {
                write!(f, "balikobot: destination writer failed: {message}")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Write {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

/// A specialized [`std::result::Result`] for the Balíkobot client.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_follows_the_sentinels() {
        assert_eq!(
            Error::InvalidRequest.to_string(),
            "balikobot: invalid request"
        );
        assert_eq!(
            Error::Unavailable { retry_after: None }.to_string(),
            "balikobot: temporarily unavailable"
        );
        assert_eq!(
            Error::Unavailable {
                retry_after: Some(Duration::from_secs(2)),
            }
            .to_string(),
            "balikobot: temporarily unavailable (retry after 2s)"
        );
        assert_eq!(
            Error::Config("user is required".to_owned()).to_string(),
            "balikobot: invalid configuration: user is required"
        );
        assert_eq!(
            Error::InvalidCode {
                kind: "carrier",
                value: "bad code!".to_owned(),
            }
            .to_string(),
            "balikobot: invalid carrier code: bad code!"
        );
    }

    #[test]
    fn retry_after_only_covers_unavailable() {
        assert_eq!(
            Error::Unavailable {
                retry_after: Some(Duration::from_secs(5)),
            }
            .retry_after(),
            Some(Duration::from_secs(5))
        );
        assert_eq!(Error::Unavailable { retry_after: None }.retry_after(), None);
        assert_eq!(Error::NotFound.retry_after(), None);
    }

    #[test]
    fn carrier_outage_requires_reconciliation() {
        assert!(Error::Ambiguous.is_ambiguous());
        assert!(Error::CarrierOutage.is_ambiguous());
        assert!(!Error::Rejected.is_ambiguous());
        assert_eq!(
            Error::CarrierOutage.to_string(),
            "balikobot: carrier reported an error during ADD"
        );
    }

    #[test]
    fn a_writer_failure_keeps_the_kind_and_the_message() {
        let error = Error::from(io::Error::new(io::ErrorKind::BrokenPipe, "target closed"));
        assert_eq!(
            error,
            Error::Write {
                kind: io::ErrorKind::BrokenPipe,
                message: "target closed".to_owned(),
            }
        );
        assert_eq!(
            error.to_string(),
            "balikobot: destination writer failed: target closed"
        );
        assert!(!error.is_ambiguous());
        assert_eq!(error.retry_after(), None);
    }
}
