use std::fmt::{Display, Formatter};

use crate::serialization::Error as DeserializationError;
use solana_client::client_error::ClientError;

#[derive(Debug)]
pub enum Error {
    BadBase58(bs58::decode::Error),
    DeserializationFailed { error: DeserializationError, field_name: &'static str },
    MismatchMessages,
    RecentHashFailed(ClientError),
    SendTransactionFailed(ClientError),
    InvalidSignature,
    KeyPairIsNotInKeys,
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadBase58(e) => write!(f, "Base58 Error: {}", e),
            Self::DeserializationFailed { error, field_name } => {
                write!(f, "Failed deserializing {}: {}", field_name, error)
            }
            Self::SendTransactionFailed(e) => write!(f, "Failed sending transaction: {}", e),
            Self::RecentHashFailed(e) => write!(f, "Failed recieving the latest hash: {}", e),
            Self::MismatchMessages => write!(f, "There is a mismatch between first_messages and second_messages"),
            Self::InvalidSignature => write!(f, "The resulting signature doesn't match the transaction"),
            Self::KeyPairIsNotInKeys => write!(f, "The provided keypair is not in the list of pubkeys"),
        }
    }
}

impl From<bs58::decode::Error> for Error {
    fn from(e: bs58::decode::Error) -> Self {
        Self::BadBase58(e)
    }
}

impl std::error::Error for Error {}
