//! The traits an adapter implements.

use crate::{
	AssetsView, BestView, BlockEvents, BlockHash, BlockRef, ChainError, ChainLimits, ClobDomain,
	ClobState, IntentStore, InvalidOperatorKey, LedgerEntry, NativeAsset, OperatorKey, Permit,
	SavedBatch, SignedBatch, Signing, Submitted, Unresolved, UnresolvedStore,
};
use clob_engine_core::AccountId;
use clob_primitives::Batch;
use futures::Stream;
use std::{future::Future, sync::Arc};

/// One connection to a chain. Cheap to clone; clones share the connection.
pub trait ChainAdapter: Clone + Send + Sync + 'static {
	/// Where the chain is, and whatever else the adapter must be told about it.
	type Config: Clone + Send + Sync + 'static;
	/// The reads of this chain.
	type Source: ChainSource + 'static;
	/// The settlement of batches on this chain.
	type Settlement: SettlementChain + 'static;

	/// Connects to the configured node, and refuses a chain whose custody code it does not know
	/// or that is not the configured one.
	fn connect(config: &Self::Config) -> impl Future<Output = Result<Self, ChainError>> + Send;
	/// The operator account of `key`, without a connection.
	fn operator_account(key: &OperatorKey) -> Result<AccountId, InvalidOperatorKey>;
	/// The reads, over this connection.
	fn source(&self) -> Self::Source;
	/// Settlement signed with `key`, over this connection. An adapter whose transactions never
	/// expire keeps the batch it sends in `store`, before it sends it.
	fn settlement(
		&self,
		key: &OperatorKey,
		store: Arc<dyn UnresolvedStore>,
	) -> Result<Self::Settlement, InvalidOperatorKey>;
	/// Settlement with `key` by one of several machines that use it, while `permit` holds. Every
	/// batch is in `store` before it is sent, at most one is open, and only final blocks decide
	/// what became of it. The open batch may be another machine's. The node must keep the state of
	/// old blocks, or it cannot say what became of a batch after a long outage.
	fn shared_settlement(
		&self,
		key: &OperatorKey,
		store: Arc<dyn IntentStore>,
		permit: Permit,
	) -> Result<Self::Settlement, InvalidOperatorKey>;
	/// What `settlement` keeps in its store, as `shared_settlement` keeps it: for an engine that
	/// becomes a member of a cluster. `me` is the operator account.
	fn own_to_shared(
		_entry: &[u8],
		_config: &Self::Config,
		_me: AccountId,
	) -> Result<SignedBatch, ChainError> {
		Err(ChainError::Store(
			"on this chain an engine alone stores no batch".into(),
		))
	}
	/// The way back. `None`: an engine alone needs to know nothing of it, because the transactions
	/// expire.
	fn shared_to_own(
		_batch: &SignedBatch,
		_config: &Self::Config,
		_me: AccountId,
	) -> Result<Option<Vec<u8>>, ChainError> {
		Ok(None)
	}
	/// The chain's limits.
	fn limits(&self) -> Result<ChainLimits, ChainError>;
	/// The EIP-712 domain at `at`.
	fn domain(&self, at: BlockHash) -> impl Future<Output = Result<ClobDomain, ChainError>> + Send;
	/// The native token's decimals, when the chain says.
	fn native_decimals(&self) -> impl Future<Output = Result<Option<u8>, ChainError>> + Send;
	/// Follows upgrades of the chain's code, so this connection keeps decoding. Runs until an
	/// error: `Rpc` when the connection ends, `ClobPalletChanged` on an upgrade the adapter
	/// does not know. `Ok` means there is nothing to follow, and it is not called again.
	fn follow_upgrades(&self) -> impl Future<Output = Result<(), ChainError>> + Send;
}

/// What the watcher reads from the chain. Every read of a block names its hash. `events` and
/// `settle_batches_in` decode a block with the code that produced it, so they cross upgrades.
pub trait ChainSource: Send + Sync {
	/// The first block that can hold events of the custody contract.
	fn first_block(&self) -> u32 {
		1
	}
	/// The newest finalized block.
	fn finalized_head(&self) -> impl Future<Output = Result<BlockRef, ChainError>> + Send;
	/// New finalized heads; a head may skip numbers. The stream ends when the subscription
	/// drops.
	fn subscribe_finalized(&self) -> impl Stream<Item = Result<BlockRef, ChainError>> + Send;
	/// Whether final block `at` is still the chain's newest block, on a chain whose operator
	/// said that it makes no block while idle. The head's age (`ChainLimits::max_head_age_ms`)
	/// then counts from this answer instead of from the block's time. Elsewhere always `false`.
	fn is_newest_block(
		&self,
		_at: BlockHash,
	) -> impl Future<Output = Result<bool, ChainError>> + Send {
		async { Ok(false) }
	}
	/// The hash of block `number`; `None` when the node gives no block of that number.
	fn block_hash(
		&self,
		number: u32,
	) -> impl Future<Output = Result<Option<BlockHash>, ChainError>> + Send;
	/// The hash of the parent of block `at`.
	fn parent_hash(
		&self,
		at: BlockHash,
	) -> impl Future<Output = Result<BlockHash, ChainError>> + Send;
	/// The block's Clob events. A read that fails or is cut short is an error, never fewer
	/// events. A chain whose freeze begins by the clock, with no event, gets
	/// `ModeChanged { Frozen }` first in the first block at or after that time, so that the
	/// same block always gives the same events.
	fn events(
		&self,
		block: BlockHash,
	) -> impl Future<Output = Result<BlockEvents, ChainError>> + Send;
	/// The block's batches that settled, in block order.
	fn settle_batches_in(
		&self,
		block: BlockHash,
	) -> impl Future<Output = Result<Vec<Batch<AccountId>>, ChainError>> + Send;
	/// The block's time, in Unix milliseconds.
	fn timestamp_ms(&self, at: BlockHash) -> impl Future<Output = Result<u64, ChainError>> + Send;
	/// The Clob state at `at`.
	fn clob_state(
		&self,
		at: BlockHash,
	) -> impl Future<Output = Result<ClobState, ChainError>> + Send;
	/// Every non-zero `Clob.Ledger` entry at `at`, sorted by `(account, asset)`.
	fn ledger(
		&self,
		at: BlockHash,
	) -> impl Future<Output = Result<Vec<LedgerEntry>, ChainError>> + Send;
	/// `native` and every other asset of the chain at `at`, with reserves and listing.
	fn assets(
		&self,
		at: BlockHash,
		native: NativeAsset,
	) -> impl Future<Output = Result<AssetsView, ChainError>> + Send;
}

/// What the settler needs from the chain. It signs with the operator's key. A batch goes out in
/// three steps, `sign`, `save`, and `send`, so that nothing is sent that a crash could lose.
pub trait SettlementChain: Send + Sync {
	/// The most batches that may be open at once, however many `ChainLimits` allows.
	fn most_unresolved(&self) -> usize {
		usize::MAX
	}
	/// Whether a batch is open until its watch says how it ended, whatever its age and whatever
	/// `best_view` shows. Nothing else is signed meanwhile.
	fn watch_decides(&self) -> bool {
		false
	}
	/// The batch an earlier run or connection sent without learning its outcome. The settler
	/// asks before anything else and submits nothing until the watch has said it.
	fn unresolved(&self) -> impl Future<Output = Result<Option<Unresolved>, ChainError>> + Send {
		async { Ok(None) }
	}
	/// New best heads; an adapter that settles on final state yields final heads, and may yield
	/// one again while the chain stands still. Each one is a chance to submit; the stream ends
	/// when the subscription drops.
	fn best_blocks(&self) -> impl Stream<Item = Result<BlockRef, ChainError>> + Send;
	/// The Clob state and `me`'s transaction nonce at `at`.
	fn best_view(
		&self,
		at: BlockRef,
		me: AccountId,
	) -> impl Future<Output = Result<BestView, ChainError>> + Send;
	/// Signs the batch with `nonce`, built at `era`, and checks it there: `Signed` only when the
	/// chain would take it. Nothing is sent or stored. `era` bounds how long the batch may wait
	/// where transactions expire (`ChainLimits::tx_lifetime_blocks`), and only names where it was
	/// built where they do not. An answer the adapter cannot name is `Undecodable`. A failed
	/// read is `Err`.
	fn sign(
		&self,
		batch: &Batch<AccountId>,
		nonce: u64,
		era: BlockRef,
	) -> impl Future<Output = Result<Signing, ChainError>> + Send;
	/// Makes the signed batch durable where the adapter keeps one, and returns only then. After
	/// `Err` nothing may be sent, also when the batch may be stored: `unresolved` says so on a
	/// new connection.
	fn save(
		&self,
		batch: SignedBatch,
	) -> impl Future<Output = Result<SavedBatch, ChainError>> + Send;
	/// Sends the newest transaction of a saved batch, which another machine may have signed, and
	/// watches all of them. A refusal that passes is `PoolRejected`, one that does not is
	/// `Refused`. `Err(ChainError::Rpc)` from an adapter that keeps no batch means that its
	/// outcome is unknown until it expires.
	fn send(&self, saved: SavedBatch)
		-> impl Future<Output = Result<Submitted, ChainError>> + Send;
}
