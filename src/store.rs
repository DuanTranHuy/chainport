//! Where an adapter keeps the batch it has sent until it knows what became of it.

use futures::future::BoxFuture;
use std::fmt;

/// An [`UnresolvedStore`] failed; the text says why.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct StoreError(pub String);

/// Holds at most one entry, opaque to everyone but the adapter that wrote it. The engine picks
/// the implementation. `save` and `clear` return only once the change is durable: the adapter
/// sends nothing before that.
pub trait UnresolvedStore: fmt::Debug + Send + Sync {
	/// The stored entry; `None` when there is none.
	fn load(&self) -> BoxFuture<'_, Result<Option<Vec<u8>>, StoreError>>;
	/// Replaces the entry, as a whole or not at all.
	fn save(&self, entry: Vec<u8>) -> BoxFuture<'_, Result<(), StoreError>>;
	/// Removes the entry.
	fn clear(&self) -> BoxFuture<'_, Result<(), StoreError>>;
}
