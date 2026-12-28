//! Why a chain read, decode, or transaction build failed.

use crate::{IntentError, StoreError};

/// The engine reconnects on `Rpc` and `Intent`, and tries again after `Disputed`; every other
/// variant halts its intake.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChainError {
	/// The node or the connection failed. The supervisor reconnects.
	#[error("chain RPC failed: {0}")]
	Rpc(String),
	/// The node's answers about a block disagree, or one of them cannot be true. A node that has
	/// not indexed the block yet does that too, so it proves nothing about the chain: the read
	/// is made again, for as long as it takes, while no order is taken.
	#[error("the node contradicts itself: {0}")]
	Disputed(String),
	/// Chain data does not decode with the types the adapter knows.
	#[error("chain data does not decode: {0}")]
	Decode(String),
	/// The chain reported a Clob event the adapter does not know; the text names it.
	#[error("unknown Clob event {0}")]
	UnknownClobEvent(String),
	/// The chain's custody code (the Clob pallet) is not a version the adapter knows.
	#[error("the Clob pallet of runtime spec {spec_version} is not one this engine knows")]
	ClobPalletChanged {
		/// The runtime spec version that was found.
		spec_version: u32,
	},
	/// The chain or its custody contract is not the one the engine is configured for, or it
	/// holds something only another holder of the operator key could have sent.
	#[error("not the configured chain: {0}")]
	WrongChain(String),
	/// The unresolved batch could not be read or stored.
	#[error("unresolved batch store: {0}")]
	Store(String),
	/// The open batch that several machines share could not be read or changed now. A new
	/// connection begins from what the store holds then.
	#[error("the shared open batch: {0}")]
	Intent(IntentError),
	/// Something the engine needs is not on chain.
	#[error("missing on chain: {0}")]
	Missing(&'static str),
}

impl From<StoreError> for ChainError {
	fn from(error: StoreError) -> ChainError {
		ChainError::Store(error.to_string())
	}
}

/// A store that fails is as bad as a disk that does; everything else passes.
impl From<IntentError> for ChainError {
	fn from(error: IntentError) -> ChainError {
		match error {
			IntentError::Store(why) => ChainError::Store(why),
			other => ChainError::Intent(other),
		}
	}
}

impl ChainError {
	/// Whether the one who watches a sent batch looks again after this error, on the same
	/// connection.
	pub fn passes(&self) -> bool {
		match self {
			ChainError::Rpc(_) | ChainError::Disputed(_) => true,
			ChainError::Intent(error) => {
				matches!(error, IntentError::Unknown | IntentError::Stale { .. })
			}
			_ => false,
		}
	}
}
