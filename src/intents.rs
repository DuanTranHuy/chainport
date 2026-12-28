//! The open batch when several machines share one operator key: it is kept in a store that all of
//! them have, and only the machine that leads changes it or sends it. There is one open batch at
//! a time.
//!
//! The engine implements `IntentStore` over its replicated log. An adapter uses it through
//! `SharedSlot`, and a watch through `Held`.

use crate::{ChainError, SavedBatch, SignedBatch, TxOutcome};
use clob_engine_core::AccountId;
use clob_primitives::Batch;
use futures::future::BoxFuture;
use std::{fmt, sync::Arc};

/// The right to act as the leader, as a number that its machine never gives twice. It ends once
/// and never comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Permit(pub u64);

/// Why a call to the store did not do what was asked. After all but `Unknown` nothing changed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntentError {
	/// The permit has ended.
	#[error("not leader: the permit has ended")]
	NotLeader,
	/// Another signing is open than the one that was named.
	#[error("stale revision: the open batch is of revision {open}")]
	Stale {
		/// The revision of the batch that is open.
		open: u64,
	},
	/// The change, or one before it, may be durable now or later. Nothing is sent and nothing is
	/// changed until `load` answers again.
	#[error("outcome unknown: what became of the last change of the open batch is not known yet")]
	Unknown,
	/// `open` found a batch already open.
	#[error("a batch is already open")]
	Occupied,
	/// No batch is open, or another one.
	#[error("the batch is not open any more")]
	Gone,
	/// The store has no room for these bytes. The open batch keeps all it had.
	#[error("the store has no room for the signed bytes")]
	Full,
	/// The store failed, or it refused a change that is not allowed.
	#[error("{0}")]
	Store(String),
}

/// How many signed transactions of one batch a store keeps, and their bytes together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedLimits {
	/// The most signed transactions of one batch.
	pub versions: usize,
	/// The most bytes of those transactions together.
	pub bytes: usize,
}

/// The one open batch of all machines. Each change returns only once it can no longer be lost,
/// or says `Unknown`. A caller that stops waiting knows as much as after `Unknown`.
pub trait IntentStore: fmt::Debug + Send + Sync {
	/// What fits in every case, with the rest of the batch and the store's own framing around it.
	fn limits(&self) -> SignedLimits;
	/// What is open now. `Unknown` while a change has no known outcome.
	fn load(&self, permit: Permit) -> BoxFuture<'_, Result<Option<SavedBatch>, IntentError>>;
	/// Opens `batch` in the empty slot, and returns its revision.
	fn open(&self, permit: Permit, batch: SignedBatch) -> BoxFuture<'_, Result<u64, IntentError>>;
	/// Replaces the signing of `revision` by `batch`: the same batch, with every transaction it
	/// had and new ones after them. Returns the new revision.
	fn append(
		&self,
		permit: Permit,
		revision: u64,
		batch: SignedBatch,
	) -> BoxFuture<'_, Result<u64, IntentError>>;
	/// Final chain state shows that none of its transactions can do anything any more.
	fn close(&self, permit: Permit, revision: u64) -> BoxFuture<'_, Result<(), IntentError>>;
	/// Whether the open batch of `revision` may go to the chain at this moment. Asked right
	/// before each send.
	fn may_send(&self, permit: Permit, revision: u64) -> bool;
	/// Whether `settled`, which took the place of the open batch on the chain, is what this
	/// engine's own records give for the same range. `false` stops settlement for a person to
	/// look at it. `settled` may be of a later epoch than the open batch: an epoch goes on with
	/// the batch ids and the records of the one before. While the records that would tell are not
	/// here yet, the answer is `Unknown`, never `false`.
	fn matches_records(
		&self,
		permit: Permit,
		settled: Batch<AccountId>,
	) -> BoxFuture<'_, Result<bool, IntentError>>;
}

/// Whether the store takes another signed transaction of the open batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
	/// At least two more fit.
	Free,
	/// One more, and none after it.
	Last,
	/// No more fit.
	Full,
}

/// The store, as the machine with `permit` uses it.
#[derive(Clone, Debug)]
pub struct SharedSlot {
	store: Arc<dyn IntentStore>,
	permit: Permit,
}

impl SharedSlot {
	/// The store as used under `permit`.
	pub fn new(store: Arc<dyn IntentStore>, permit: Permit) -> SharedSlot {
		SharedSlot { store, permit }
	}

	/// What is open now.
	pub async fn load(&self) -> Result<Option<SavedBatch>, ChainError> {
		Ok(self.store.load(self.permit).await?)
	}

	/// Opens `batch` in the empty slot.
	pub async fn open(&self, batch: SignedBatch) -> Result<SavedBatch, ChainError> {
		match self.store.open(self.permit, batch.clone()).await {
			Ok(revision) => Ok(SavedBatch { batch, revision }),
			// Trying again would not help: the batch was cut too large for the store.
			Err(IntentError::Full) => Err(ChainError::Store(format!(
				"batch {} does not fit the shared store",
				batch.batch_id
			))),
			Err(error) => Err(error.into()),
		}
	}

	/// Fails unless the batch of `revision` may go to the chain at this moment.
	pub async fn check_send(&self, revision: u64) -> Result<(), ChainError> {
		if self.store.may_send(self.permit, revision) {
			return Ok(());
		}
		Err(match self.store.load(self.permit).await {
			Err(error) => error,
			Ok(Some(open)) if open.revision != revision => IntentError::Stale {
				open: open.revision,
			},
			Ok(Some(_)) => IntentError::Unknown,
			Ok(None) => IntentError::Gone,
		}
		.into())
	}

	/// Room for more signed transactions of `batch`, estimated from the size of its newest one.
	pub fn room(&self, batch: &SignedBatch) -> Room {
		let limits = self.store.limits();
		let held: usize = batch.signed.iter().map(Vec::len).sum();
		// Other fees make a transaction a few bytes longer.
		let next = batch.newest().map_or(0, <[u8]>::len).saturating_add(64);
		let fits = |more: usize| {
			batch.signed.len().saturating_add(more) <= limits.versions
				&& next.saturating_mul(more).saturating_add(held) <= limits.bytes
		};
		match (fits(1), fits(2)) {
			(_, true) => Room::Free,
			(true, false) => Room::Last,
			(false, false) => Room::Full,
		}
	}

	/// See [`IntentStore::matches_records`].
	pub async fn matches_records(&self, settled: Batch<AccountId>) -> Result<bool, ChainError> {
		Ok(self.store.matches_records(self.permit, settled).await?)
	}
}

/// What a look at the store found.
#[derive(Debug, PartialEq, Eq)]
pub enum Synced {
	/// The store holds what this watch last saw.
	Same,
	/// A change whose outcome was not known became durable.
	Changed(SignedBatch),
	/// The batch is closed, and these are its outcomes.
	Closed(Vec<TxOutcome>),
}

/// One open batch while its watch resolves it. The outcome of each change may stay unknown for a
/// while, so `sync` comes before each look at the chain.
#[derive(Debug)]
pub struct Held {
	slot: SharedSlot,
	revision: u64,
	batch_id: u64,
	nonce: u64,
	/// How the batch ended, until the store has closed it.
	ended: Option<Vec<TxOutcome>>,
}

impl Held {
	/// Holds the open batch `saved` for its watch.
	pub fn new(slot: SharedSlot, saved: &SavedBatch) -> Held {
		Held {
			slot,
			revision: saved.revision,
			batch_id: saved.batch.batch_id,
			nonce: saved.batch.nonce,
			ended: None,
		}
	}

	/// The slot the batch is held in.
	pub fn slot(&self) -> &SharedSlot {
		&self.slot
	}

	/// Takes up what the store holds now, and goes on with a close that has begun.
	pub async fn sync(&mut self) -> Result<Synced, ChainError> {
		let now = (self.slot.load().await?)
			.filter(|now| (now.batch.batch_id, now.batch.nonce) == (self.batch_id, self.nonce));
		match (now, self.ended.take()) {
			(None, Some(ended)) => Ok(Synced::Closed(ended)),
			(None, None) => Err(IntentError::Gone.into()),
			(Some(now), ended) => {
				let changed = now.revision != self.revision;
				self.revision = now.revision;
				match ended {
					Some(ended) => self.close(ended).await.map(Synced::Closed),
					None if changed => Ok(Synced::Changed(now.batch)),
					None => Ok(Synced::Same),
				}
			}
		}
	}

	/// Replaces the open batch by `batch`: the same one, with new signed transactions after the old.
	pub async fn append(&mut self, batch: SignedBatch) -> Result<(), ChainError> {
		let SharedSlot { store, permit } = &self.slot;
		self.revision = store.append(*permit, self.revision, batch).await?;
		Ok(())
	}

	/// Closes the batch, which ended with `outcomes`. After an error the next `sync` goes on.
	pub async fn close(&mut self, outcomes: Vec<TxOutcome>) -> Result<Vec<TxOutcome>, ChainError> {
		let SharedSlot { store, permit } = &self.slot;
		let closed = store.close(*permit, self.revision).await;
		if let Err(error) = closed {
			self.ended = Some(outcomes);
			return Err(error.into());
		}
		Ok(outcomes)
	}

	/// Fails unless the batch may go to the chain at this moment.
	pub async fn check_send(&self) -> Result<(), ChainError> {
		self.slot.check_send(self.revision).await
	}
}

#[cfg(test)]
mod tests;
