//! An in-memory `IntentStore` for tests: several machines, one open batch, and answers that get
//! lost. It keeps the rules that a replicated log keeps: only the newest permit acts, a change to
//! the open batch names its revision, an append only adds transactions, and after a lost answer
//! the leader's reads and changes are `Unknown` until the outcome is known or another leader
//! takes over.

use crate::{IntentError, IntentStore, Permit, SavedBatch, SignedBatch, SignedLimits};
use clob_engine_core::AccountId;
use clob_primitives::Batch;
use futures::future::{ready, BoxFuture};
use std::sync::{Mutex, MutexGuard};

/// What happens to the next change. Its caller hears `Unknown`, and so does everyone after it
/// until `FakeCluster::known` or another leader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
	/// The change is durable.
	Answer,
	/// It never happens.
	Change,
}

#[derive(Debug)]
struct State {
	permits: u64,
	index: u64,
	open: Option<SavedBatch>,
	lose: Option<Lost>,
	refuse: Option<IntentError>,
	fails: Option<IntentError>,
	unknown: bool,
	limits: SignedLimits,
	matches: bool,
	asked: Vec<Batch<AccountId>>,
}

/// The fake store. It is shared by all the machines of a test.
#[derive(Debug)]
pub struct FakeCluster(Mutex<State>);

impl Default for FakeCluster {
	fn default() -> FakeCluster {
		FakeCluster(Mutex::new(State {
			permits: 0,
			index: 0,
			open: None,
			lose: None,
			refuse: None,
			fails: None,
			unknown: false,
			limits: SignedLimits {
				versions: 16,
				bytes: 3 << 20,
			},
			matches: true,
			asked: Vec::new(),
		}))
	}
}

impl FakeCluster {
	fn state(&self) -> MutexGuard<'_, State> {
		self.0.lock().expect("no test panics with the lock")
	}

	/// The permit of a new leader. The one before it ends.
	pub fn lead(&self) -> Permit {
		let mut state = self.state();
		state.unknown = false;
		state.permits += 1;
		Permit(state.permits)
	}

	/// Makes the answer to the next change, or the change itself, get lost.
	pub fn lose_next(&self, lost: Lost) {
		self.state().lose = Some(lost);
	}

	/// The next change is refused like this, and nothing changes.
	pub fn refuse_next(&self, error: IntentError) {
		self.state().refuse = Some(error);
	}

	/// Every call of the leader fails like this from now on.
	pub fn fail_with(&self, error: Option<IntentError>) {
		self.state().fails = error;
	}

	/// The outcome of the last change is known now.
	pub fn known(&self) {
		self.state().unknown = false;
	}

	/// Sets what `limits` answers from now on.
	pub fn set_limits(&self, limits: SignedLimits) {
		self.state().limits = limits;
	}

	/// What `matches_records` answers: `true` at first.
	pub fn set_matches(&self, matches: bool) {
		self.state().matches = matches;
	}

	/// The batches `matches_records` was asked about.
	pub fn asked(&self) -> Vec<Batch<AccountId>> {
		self.state().asked.clone()
	}

	/// What is open, whoever leads.
	pub fn now(&self) -> Option<SavedBatch> {
		self.state().open.clone()
	}

	/// Puts something there that no leader of this engine would.
	pub fn plant(&self, open: Option<SavedBatch>) {
		self.state().open = open;
	}
}

impl State {
	fn check(&self, permit: Permit) -> Result<(), IntentError> {
		if permit != Permit(self.permits) {
			Err(IntentError::NotLeader)
		} else if let Some(error) = &self.fails {
			Err(error.clone())
		} else if self.unknown {
			Err(IntentError::Unknown)
		} else {
			Ok(())
		}
	}

	fn check_revision(&self, revision: u64) -> Result<&SavedBatch, IntentError> {
		match &self.open {
			None => Err(IntentError::Gone),
			Some(open) if open.revision != revision => Err(IntentError::Stale {
				open: open.revision,
			}),
			Some(open) => Ok(open),
		}
	}

	fn check_size(&self, batch: &SignedBatch) -> Result<(), IntentError> {
		let bytes: usize = batch.signed.iter().map(Vec::len).sum();
		if batch.signed.len() > self.limits.versions || bytes > self.limits.bytes {
			return Err(IntentError::Full);
		}
		Ok(())
	}

	fn commit<T>(&mut self, open: Option<SavedBatch>, answer: T) -> Result<T, IntentError> {
		if let Some(error) = self.refuse.take() {
			return Err(error);
		}
		let lost = self.lose.take();
		if lost != Some(Lost::Change) {
			self.open = open;
		}
		self.unknown = lost.is_some();
		match lost {
			Some(_) => Err(IntentError::Unknown),
			None => Ok(answer),
		}
	}
}

impl IntentStore for FakeCluster {
	fn limits(&self) -> SignedLimits {
		self.state().limits
	}

	fn load(&self, permit: Permit) -> BoxFuture<'_, Result<Option<SavedBatch>, IntentError>> {
		let state = self.state();
		let open = state.check(permit).map(|()| state.open.clone());
		Box::pin(ready(open))
	}

	fn open(&self, permit: Permit, batch: SignedBatch) -> BoxFuture<'_, Result<u64, IntentError>> {
		let change = || {
			let mut state = self.state();
			state.check(permit)?;
			state.check_size(&batch)?;
			if state.open.is_some() {
				return Err(IntentError::Occupied);
			}
			if batch.signed.is_empty() {
				return Err(IntentError::Store("nothing is signed".into()));
			}
			state.index += 1;
			let revision = state.index;
			state.commit(Some(SavedBatch { batch, revision }), revision)
		};
		Box::pin(ready(change()))
	}

	fn append(
		&self,
		permit: Permit,
		revision: u64,
		batch: SignedBatch,
	) -> BoxFuture<'_, Result<u64, IntentError>> {
		let change = || {
			let mut state = self.state();
			state.check(permit)?;
			let open = state.check_revision(revision)?;
			let same = SignedBatch {
				signed: open.batch.signed.clone(),
				valid_until: open.batch.valid_until,
				..batch.clone()
			} == open.batch;
			let adds = batch.signed.len() > open.batch.signed.len()
				&& batch.signed.starts_with(&open.batch.signed);
			if !same || !adds {
				return Err(IntentError::Store(
					"not the same batch, or a lost one".into(),
				));
			}
			state.check_size(&batch)?;
			state.index += 1;
			let revision = state.index;
			state.commit(Some(SavedBatch { batch, revision }), revision)
		};
		Box::pin(ready(change()))
	}

	fn close(&self, permit: Permit, revision: u64) -> BoxFuture<'_, Result<(), IntentError>> {
		let change = || {
			let mut state = self.state();
			state.check(permit)?;
			state.check_revision(revision)?;
			state.index += 1;
			state.commit(None, ())
		};
		Box::pin(ready(change()))
	}

	fn may_send(&self, permit: Permit, revision: u64) -> bool {
		let state = self.state();
		state.check(permit).is_ok() && state.check_revision(revision).is_ok()
	}

	fn matches_records(
		&self,
		permit: Permit,
		settled: Batch<AccountId>,
	) -> BoxFuture<'_, Result<bool, IntentError>> {
		let mut state = self.state();
		let answer = state.check(permit).map(|()| state.matches);
		state.asked.push(settled);
		Box::pin(ready(answer))
	}
}
