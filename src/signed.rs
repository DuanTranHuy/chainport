//! A batch as the transaction that carries it: signed, then saved, then sent.

use crate::BlockRef;
use clob_engine_core::AccountId;
use std::fmt;

/// A signed batch and what is needed to recognise it, send it, and find out what became of it.
/// It is enough for another machine with the same key and the same chain.
#[derive(Clone, PartialEq, Eq)]
pub struct SignedBatch {
	/// The id of the chain it is for.
	pub chain_id: u64,
	/// The address of the custody contract or account.
	pub vault: [u8; 20],
	/// The operator account that signed.
	pub signer: AccountId,
	/// The settlement epoch of the batch.
	pub epoch: u32,
	/// The batch number.
	pub batch_id: u64,
	/// First journal `seq` the batch covers.
	pub seq_start: u64,
	/// Last journal `seq` the batch covers.
	pub seq_end: u64,
	/// Which batch this is, whatever transaction carries it. The adapter that signed it says how
	/// it is made.
	pub digest: [u8; 32],
	/// The signer's transaction nonce.
	pub nonce: u64,
	/// The block it was built at. It is in no block up to this one.
	pub built_at: BlockRef,
	/// The last block that can hold any of the transactions. `None` when they never expire.
	pub valid_until: Option<u64>,
	/// The signed transactions, oldest first. All have the same nonce and the same call, so at
	/// most one can land, and any of them may.
	pub signed: Vec<Vec<u8>>,
}

/// Without the signed bytes: whoever has them can send the transaction.
impl fmt::Debug for SignedBatch {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		let sizes: Vec<usize> = self.signed.iter().map(Vec::len).collect();
		f.debug_struct("SignedBatch")
			.field("chain_id", &self.chain_id)
			.field("epoch", &self.epoch)
			.field("batch_id", &self.batch_id)
			.field("seqs", &(self.seq_start..=self.seq_end))
			.field("nonce", &self.nonce)
			.field("built_at", &self.built_at.number)
			.field("valid_until", &self.valid_until)
			.field("signed_bytes", &sizes)
			.finish_non_exhaustive()
	}
}

impl SignedBatch {
	/// The version to send: the last one signed.
	pub fn newest(&self) -> Option<&[u8]> {
		self.signed.last().map(Vec::as_slice)
	}
}

/// A signed batch that `SettlementChain::save` has made durable, as far as the adapter needs
/// that. Only such a batch is sent. Only an implementation of `save` or of a store makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedBatch {
	/// The batch as saved.
	pub batch: SignedBatch,
	/// Which signing the store holds. 0 where nothing is shared.
	pub revision: u64,
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	pub(crate) fn signed(batch_id: u64, nonce: u64) -> SignedBatch {
		SignedBatch {
			chain_id: 42,
			vault: [1; 20],
			signer: AccountId([2; 20]),
			epoch: 0,
			batch_id,
			seq_start: 1,
			seq_end: 9,
			digest: [3; 32],
			nonce,
			built_at: BlockRef::default(),
			valid_until: None,
			signed: vec![vec![7; 5]],
		}
	}

	#[test]
	fn debug_hides_the_signed_bytes() {
		let shown = format!("{:?}", signed(1, 5));
		assert!(shown.contains("signed_bytes: [5]"), "{shown}");
		assert!(!shown.contains("7, 7"), "{shown}");
	}
}
