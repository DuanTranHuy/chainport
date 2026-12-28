//! What the engine knows about the chain: blocks, the Clob state at one of them, the assets,
//! and the EIP-712 domain. Every chain gives the same views; the adapter reads them.

use clob_engine_core::AccountId;
use clob_primitives::AssetKind;
use std::{collections::BTreeMap, fmt};

/// The longest asset symbol the engine serves, in characters. The gateway's wire contract
/// allows no longer symbol; change both together.
pub const MAX_SYMBOL_CHARS: usize = 64;

/// One `Clob.Ledger` entry: `(account, asset, amount)`.
pub type LedgerEntry = (AccountId, AssetKind, u128);

/// A block's 32-byte hash. `Debug` shows all of it, `Display` its first and last two bytes.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockHash(pub [u8; 32]);

impl fmt::Debug for BlockHash {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		write!(f, "0x{}", hex::encode(self.0))
	}
}

impl fmt::Display for BlockHash {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		let (first, last) = (&self.0[..2], &self.0[30..]);
		write!(f, "0x{}\u{2026}{}", hex::encode(first), hex::encode(last))
	}
}

/// A block, by number and hash.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockRef {
	/// Block number.
	pub number: u32,
	/// Block hash.
	pub hash: [u8; 32],
}

/// The custody contract's mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChainMode {
	/// Normal operation.
	#[default]
	Active,
	/// Only settling works until `until`; the chain then freezes. A block number or a Unix
	/// second, in the unit of `ChainLimits::withdraw_timeout`.
	Draining {
		/// When draining ends.
		until: u32,
	},
	/// The freeze is in force until the chain is unfrozen.
	Frozen,
}

/// The Clob state at one block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClobState {
	/// The last settled batch number.
	pub last_batch_id: u64,
	/// The last journal `seq` a settled batch covered.
	pub last_seq: u64,
	/// The current settlement epoch.
	pub epoch: u32,
	/// The custody contract's mode.
	pub mode: ChainMode,
	/// The operator account; `None` when none is set.
	pub operator: Option<AccountId>,
	/// The treasury account; `None` when none is set.
	pub treasury: Option<AccountId>,
	/// The account that collects fees; `None` when none is set.
	pub fee_account: Option<AccountId>,
	/// Withdraw requests the chain still holds.
	pub live_withdrawals: u32,
}

/// The newest finalized block the watcher has processed and the Clob state there. It never
/// moves backwards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChainView {
	/// The finalized block.
	pub finalized: BlockRef,
	/// The Clob state at that block.
	pub state: ClobState,
}

/// One asset as the chain describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainAsset {
	/// The asset's id.
	pub kind: AssetKind,
	/// The token contract users deposit and withdraw with; the zero address for the native coin.
	pub token: [u8; 20],
	/// The asset's ticker symbol.
	pub symbol: String,
	/// Decimal places of one whole unit.
	pub decimals: u8,
	/// The smallest balance the chain keeps.
	pub min_balance: u128,
	/// The custody reserve of this asset.
	pub reserve: u128,
	/// Whether the asset is listed.
	pub listed: bool,
}

impl ChainAsset {
	/// A symbol from `pallet-assets` metadata bytes: lossy UTF-8, cut to `MAX_SYMBOL_CHARS`
	/// characters.
	pub fn symbol_from_metadata(bytes: &[u8]) -> String {
		String::from_utf8_lossy(bytes)
			.chars()
			.take(MAX_SYMBOL_CHARS)
			.collect()
	}
}

/// Every asset the chain knows, native first and then by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AssetsView {
	/// Each asset by its id.
	pub assets: BTreeMap<AssetKind, ChainAsset>,
	/// For a chain where every token address is this prefix and then the asset id
	/// (`prefixed_token`), so an asset that is gone from `assets` still has its address.
	pub token_prefix: Option<[u8; 4]>,
}

impl AssetsView {
	/// The token address of `kind`, or the zero address when nothing here says it.
	pub fn token(&self, kind: AssetKind) -> [u8; 20] {
		match (self.assets.get(&kind), self.token_prefix) {
			(Some(known), _) => known.token,
			(None, Some(prefix)) => prefixed_token(prefix, kind),
			(None, None) => [0; 20],
		}
	}
}

/// `prefix`, then the asset id as 16 big-endian bytes; the zero address for the native coin.
pub fn prefixed_token(prefix: [u8; 4], kind: AssetKind) -> [u8; 20] {
	let mut token = [0; 20];
	if let AssetKind::Asset(id) = kind {
		token[..4].copy_from_slice(&prefix);
		token[4..].copy_from_slice(&u128::from(id).to_be_bytes());
	}
	token
}

/// The best block, the Clob state there, and the operator's account nonce there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BestView {
	/// The best block.
	pub block: BlockRef,
	/// The Clob state at that block.
	pub state: ClobState,
	/// The operator's transaction nonce at that block.
	pub nonce: u64,
}

/// The native token as the engine presents it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeAsset {
	/// The native token's ticker symbol.
	pub symbol: String,
	/// Decimal places of one whole token.
	pub decimals: u8,
}

/// The chain-specific half of the EIP-712 domain. The name and version are fixed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClobDomain {
	/// The chain's EVM chain id.
	pub chain_id: u64,
	/// The account that holds custody.
	pub verifying_contract: [u8; 20],
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn block_hashes_show_in_full_or_short() {
		let mut hash = BlockHash([0xAB; 32]);
		hash.0[31] = 0x01;
		assert_eq!(format!("{hash:?}"), format!("0x{}01", "ab".repeat(31)));
		assert_eq!(hash.to_string(), "0xabab\u{2026}ab01");
	}

	#[test]
	fn an_unlisted_asset_has_the_prefixed_token_or_none() {
		let prefix = [0xFF; 4];
		let mut seven = [0; 20];
		seven[..4].copy_from_slice(&prefix);
		seven[19] = 7;
		assert_eq!(prefixed_token(prefix, AssetKind::Asset(7)), seven);
		assert_eq!(prefixed_token(prefix, AssetKind::Native), [0; 20]);
		let max = prefixed_token(prefix, AssetKind::Asset(u32::MAX));
		assert_eq!(max[4..16], [0; 12]);
		assert_eq!(max[16..], [0xFF; 4]);

		let with_prefix = AssetsView {
			token_prefix: Some(prefix),
			..AssetsView::default()
		};
		assert_eq!(with_prefix.token(AssetKind::Asset(7)), seven);
		assert_eq!(AssetsView::default().token(AssetKind::Asset(7)), [0; 20]);
	}

	#[test]
	fn symbols_are_lossy_and_bounded() {
		assert_eq!(ChainAsset::symbol_from_metadata(b"USDC"), "USDC");
		assert_eq!(
			ChainAsset::symbol_from_metadata(&[b'A', 0xFF, b'B']),
			"A\u{FFFD}B"
		);
		let long = "\u{00E9}".repeat(100);
		let cut = ChainAsset::symbol_from_metadata(long.as_bytes());
		assert_eq!(cut.chars().count(), MAX_SYMBOL_CHARS);
		assert!(long.starts_with(&cut));
	}
}
