//! What becomes of a submitted batch. Each adapter maps its own errors to these types:
//! ordering problems retry, wrong data or a wrong signer fails closed, and an answer the
//! adapter cannot name fails closed (`Submitted::Undecodable`).

use crate::{BlockRef, SignedBatch};
use futures::Stream;
use std::{fmt, pin::Pin};

/// The outcomes of one submitted transaction, in order.
pub type TxWatch = Pin<Box<dyn Stream<Item = TxOutcome> + Send>>;

/// What became of an attempt to sign a batch.
#[derive(Debug)]
pub enum Signing {
	/// Valid at the block it was built at, and not sent.
	Signed(SignedBatch),
	/// Nothing was signed that can be sent.
	NotSent(NotSent),
}

/// What became of one send.
pub enum Submitted {
	/// Sent, and it may land; its outcomes follow. An adapter whose node may keep a transaction
	/// it answered with an error, or whose batches are saved first, reports every attempted send
	/// like this.
	Watching(TxWatch),
	/// The batch did not go out.
	NotSent(NotSent),
}

impl fmt::Debug for Submitted {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		match self {
			Submitted::Watching(_) => f.write_str("Watching(..)"),
			Submitted::NotSent(why) => f.debug_tuple("NotSent").field(why).finish(),
		}
	}
}

/// Why a batch did not go out. It cannot land.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotSent {
	/// The chain says the transaction is invalid at the best block.
	Invalid(Rejection),
	/// The chain cannot say whether the transaction is valid.
	Unknown(String),
	/// The chain refused the transaction with an answer the adapter cannot name.
	Undecodable(String),
	/// The transaction pool rejected a transaction that was valid at the best block, for a
	/// reason that passes: its order, its price, or a full pool. The settler retries it without
	/// end, so no other refusal may be reported here.
	PoolRejected {
		/// The pool's error code.
		code: i32,
		/// The pool's error message.
		message: String,
	},
	/// Nothing can be sent until the operator acts. An operator that cannot pay is
	/// `Invalid(Rejection::CannotPay)`.
	Refused(String),
}

/// Why the chain says a transaction is invalid. Each detail is the chain's own name for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
	/// It does not fit the chain as it is now (its nonce, its age, or a full block): the next
	/// best block may take it.
	NotNow(String),
	/// The operator cannot pay the fee.
	CannotPay(String),
	/// The signer may not send it.
	BadSigner(String),
	/// Its data or signature is wrong: sending it again cannot help.
	Invalid(String),
}

impl Rejection {
	/// The chain's own name for the reason.
	pub fn detail(&self) -> &str {
		match self {
			Rejection::NotNow(detail)
			| Rejection::CannotPay(detail)
			| Rejection::BadSigner(detail)
			| Rejection::Invalid(detail) => detail,
		}
	}
}

/// A batch that was sent before this connection and whose outcome is still unknown.
pub struct Unresolved {
	/// The batch number.
	pub batch_id: u64,
	/// The last journal `seq` the batch covers.
	pub seq_end: u64,
	/// The block it was built at.
	pub era: BlockRef,
	/// Reports what becomes of it.
	pub watch: TxWatch,
}

/// Why a batch that reached a block failed there. A batch whose place in the sequence was taken
/// meanwhile failed with `Clob("BatchOutOfOrder")`, however the chain words it: the settler then
/// builds again instead of halting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DispatchFailure {
	/// A `pallet-clob` error, by name. Every chain's vault uses the same names.
	Clob(String),
	/// Any other failure, described.
	Other(String),
}

/// What became of a submitted transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TxOutcome {
	/// The transaction is in a best block, which may still be replaced.
	InBest {
		/// The block that has it.
		block: BlockRef,
		/// Whether the batch applied there, or why it failed.
		result: Result<(), DispatchFailure>,
	},
	/// The block that has the transaction is final.
	Finalized {
		/// The final block.
		block: BlockRef,
	},
	/// No longer in the best block. The pool keeps it and includes it again.
	Retracted,
	/// The node dropped the transaction from its pool; the text says why.
	Dropped(String),
	/// The node found the transaction invalid; the text says why.
	Invalid(String),
	/// The node reported an error for the transaction; the text describes it.
	Error(String),
	/// Not an end: the transaction was sent and may still land, but the node keeps refusing it
	/// for this reason. The adapter goes on trying; new orders wait until it is `Unstuck`.
	Stuck(String),
	/// The node takes the transaction, or a block has it. Follows a `Stuck`, or comes first for
	/// a batch of an earlier run.
	Unstuck,
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn debug_never_needs_the_watch() {
		let watching = Submitted::Watching(Box::pin(futures::stream::empty()));
		assert_eq!(format!("{watching:?}"), "Watching(..)");
		let rejected = Rejection::Invalid("BadProof".into());
		assert_eq!(rejected.detail(), "BadProof");
		assert_eq!(
			format!("{:?}", Submitted::NotSent(NotSent::Invalid(rejected))),
			"NotSent(Invalid(Invalid(\"BadProof\")))"
		);
	}
}
