//! The boundary between an order book exchange and the chain it settles on. The exchange, called the
//! engine here, reads and settles only through these traits and types. An adapter implements them for
//! one kind of chain.
//!
//! This crate has no chain client, and no engine. It takes the account id from `clob-engine-core`,
//! and the batch and market types from `clob-primitives`.
//!
//! # Writing an adapter
//!
//! - [`ChainAdapter`] is one connection. It refuses a chain that is not the configured one, tells the
//!   [`ChainLimits`] and the [`ClobDomain`], and hands out the two parts below.
//! - [`ChainSource`] is the reads: final blocks, their [`ClobEvent`]s, and the [`ClobState`], ledger,
//!   and assets at a block. Every read of a block names its hash. A read that fails or is cut short
//!   is an error, never fewer events.
//! - [`SettlementChain`] is how a batch reaches the chain.
//!
//! Every chain uses the same names for events and errors, so map yours to them. If the chain says
//! something you cannot name, say so ([`NotSent::Undecodable`]) and let a person look.
//!
//! # Settling a batch
//!
//! 1. [`SettlementChain::sign`] signs the batch and checks that the chain would take it.
//! 2. [`SettlementChain::save`] makes it durable, if the adapter keeps batches.
//! 3. [`SettlementChain::send`] sends it. The [`TxWatch`] then tells each [`TxOutcome`].
//!
//! Nothing is sent before it is saved, so a crash cannot lose a batch that may land. After a restart,
//! [`SettlementChain::unresolved`] gives the batch whose outcome is not known yet. Nothing new is sent
//! until its watch has told.
//!
//! # What the engine provides
//!
//! The engine implements the store that an adapter saves to:
//!
//! - [`UnresolvedStore`] for one machine alone. It holds at most one entry, which only the adapter
//!   can read.
//! - [`IntentStore`] for several machines that share one operator key. It holds the one open batch of
//!   all of them. Only the machine with the current [`Permit`] may change or send it. An adapter uses
//!   it through [`SharedSlot`], and a watch through [`Held`].
//!
//! # Testing
//!
//! The `fake` feature adds `fake::FakeCluster`, an [`IntentStore`] in memory. It plays several
//! leaders, and can lose the answer to a change or the change itself. There is no fake chain: test an
//! adapter against its own kind of chain.

#![doc(
	html_logo_url = "https://raw.githubusercontent.com/DuanTranHuy/chainport/main/docs/assets/icon.svg"
)]
#![doc(
	html_favicon_url = "https://raw.githubusercontent.com/DuanTranHuy/chainport/main/docs/assets/icon.svg"
)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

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

/// Compiles and runs the examples in the README with `cargo test --doc`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
