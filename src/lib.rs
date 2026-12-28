//! The boundary between the CLOB engine and the chain it runs on. The engine reads and settles
//! only through these traits and types; an adapter crate implements them for one kind of chain
//! (`clob-adapter-substrate` for `pallet-clob`, `clob-adapter-evm` for `ClobVault.sol`).
//!
//! This crate names no chain client, and it does not depend on the engine: wire rendering,
//! intake halts, and the settler's policy stay there.

mod adapter;
mod error;
mod events;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
mod intents;
mod key;
mod limits;
mod settle;
mod signed;
mod store;
mod views;

pub use adapter::{ChainAdapter, ChainSource, SettlementChain};
pub use error::ChainError;
pub use events::{BlockEvents, ClobEvent, CLOB_EVENT_NAMES};
pub use intents::{Held, IntentError, IntentStore, Permit, Room, SharedSlot, SignedLimits, Synced};
pub use key::{InvalidOperatorKey, OperatorKey};
pub use limits::{BatchCost, ChainLimits, Timeout};
pub use settle::{
	DispatchFailure, NotSent, Rejection, Signing, Submitted, TxOutcome, TxWatch, Unresolved,
};
pub use signed::{SavedBatch, SignedBatch};
pub use store::{StoreError, UnresolvedStore};
pub use views::{
	prefixed_token, AssetsView, BestView, BlockHash, BlockRef, ChainAsset, ChainMode, ChainView,
	ClobDomain, ClobState, LedgerEntry, NativeAsset, MAX_SYMBOL_CHARS,
};
