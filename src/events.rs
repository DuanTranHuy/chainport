//! The Clob events of a block. Every chain reports the events of `pallet_clob::Event`, with the
//! same names and meaning.

use crate::ChainMode;
use clob_engine_core::AccountId;
use clob_primitives::{AssetKind, Epoch, MarketConfig, MarketId, WithdrawId};

/// The `pallet_clob::Event` variant names, in pallet order.
pub const CLOB_EVENT_NAMES: [&str; 16] = [
	"OperatorSet",
	"FeeAccountSet",
	"MarketCreated",
	"MarketUpdated",
	"Deposited",
	"WithdrawRequested",
	"BatchSettled",
	"Withdrawn",
	"WithdrawRejected",
	"WithdrawFailed",
	"ModeChanged",
	"Unfrozen",
	"EmergencyWithdrawn",
	"StaleWithdrawReaped",
	"TreasurySet",
	"ReserveFunded",
];

/// `pallet_clob::Event`, with the same field types in the same order. `WithdrawFailed` drops
/// its `DispatchError`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClobEvent {
	/// The operator was set or removed.
	OperatorSet {
		/// The new operator; `None` when there is none.
		operator: Option<AccountId>,
	},
	/// The fee account was set.
	FeeAccountSet {
		/// The new fee account.
		account: AccountId,
	},
	/// A treasury-funded market was listed.
	MarketCreated {
		/// The new market's id.
		id: MarketId,
		/// Assets, tick and lot sizes, fees, bands, and limits.
		config: MarketConfig,
		/// Reference price in ticks until the first trade.
		initial_price_ticks: u64,
		/// Base asset the treasury funded the market with, in its smallest units.
		base_amount: u128,
		/// Quote asset the treasury funded the market with, in its smallest units.
		quote_amount: u128,
		/// Base units credited to the treasury's ledger, at most `base_amount`.
		base_credited: u128,
		/// Quote units credited to the treasury's ledger, at most `quote_amount`.
		quote_credited: u128,
	},
	/// A market's trading rules changed.
	MarketUpdated {
		/// The market.
		id: MarketId,
		/// The new configuration.
		config: MarketConfig,
	},
	/// An account deposited on chain.
	Deposited {
		/// The depositor.
		who: AccountId,
		/// The deposited asset.
		asset: AssetKind,
		/// Amount in the asset's smallest units.
		amount: u128,
	},
	/// An account asked to withdraw.
	WithdrawRequested {
		/// The request id, assigned on chain.
		id: WithdrawId,
		/// The requesting account.
		who: AccountId,
		/// The asset to withdraw.
		asset: AssetKind,
		/// Requested amount in the asset's smallest units.
		amount: u128,
	},
	/// A settlement batch was applied on chain.
	BatchSettled {
		/// The batch's settlement epoch.
		epoch: Epoch,
		/// The batch number.
		batch_id: u64,
		/// The last journal `seq` the batch covers.
		seq_end: u64,
		/// Keccak-256 Merkle root of the covered records.
		inputs_root: [u8; 32],
		/// Keccak-256 Merkle root of the fills those records made.
		fills_root: [u8; 32],
	},
	/// A withdraw request was paid out.
	Withdrawn {
		/// The request.
		id: WithdrawId,
		/// The account paid.
		who: AccountId,
		/// The asset paid.
		asset: AssetKind,
		/// Amount paid in the asset's smallest units.
		amount: u128,
	},
	/// A withdraw request was rejected: a batch answered it with 0.
	WithdrawRejected {
		/// The request.
		id: WithdrawId,
	},
	/// The payout of a withdraw request failed.
	WithdrawFailed {
		/// The request.
		id: WithdrawId,
	},
	/// The custody contract's mode changed.
	ModeChanged {
		/// The new mode.
		mode: ChainMode,
	},
	/// The chain left the frozen mode and started a new epoch.
	Unfrozen {
		/// The new settlement epoch.
		epoch: Epoch,
	},
	/// While frozen, an account withdrew directly, without the operator.
	EmergencyWithdrawn {
		/// The withdrawing account.
		who: AccountId,
		/// The withdrawn asset.
		asset: AssetKind,
		/// Amount paid out in the asset's smallest units.
		amount: u128,
	},
	/// A stale withdraw request was removed.
	StaleWithdrawReaped {
		/// The request.
		id: WithdrawId,
	},
	/// The treasury account was set.
	TreasurySet {
		/// The new treasury.
		account: AccountId,
	},
	/// An account added to the custody reserve of an asset.
	ReserveFunded {
		/// The funder.
		who: AccountId,
		/// The funded asset.
		asset: AssetKind,
		/// Amount in the asset's smallest units.
		amount: u128,
	},
}

impl ClobEvent {
	/// The pallet's variant name.
	pub fn name(&self) -> &'static str {
		match self {
			ClobEvent::OperatorSet { .. } => "OperatorSet",
			ClobEvent::FeeAccountSet { .. } => "FeeAccountSet",
			ClobEvent::MarketCreated { .. } => "MarketCreated",
			ClobEvent::MarketUpdated { .. } => "MarketUpdated",
			ClobEvent::Deposited { .. } => "Deposited",
			ClobEvent::WithdrawRequested { .. } => "WithdrawRequested",
			ClobEvent::BatchSettled { .. } => "BatchSettled",
			ClobEvent::Withdrawn { .. } => "Withdrawn",
			ClobEvent::WithdrawRejected { .. } => "WithdrawRejected",
			ClobEvent::WithdrawFailed { .. } => "WithdrawFailed",
			ClobEvent::ModeChanged { .. } => "ModeChanged",
			ClobEvent::Unfrozen { .. } => "Unfrozen",
			ClobEvent::EmergencyWithdrawn { .. } => "EmergencyWithdrawn",
			ClobEvent::StaleWithdrawReaped { .. } => "StaleWithdrawReaped",
			ClobEvent::TreasurySet { .. } => "TreasurySet",
			ClobEvent::ReserveFunded { .. } => "ReserveFunded",
		}
	}

	/// Whether the event changes what `AssetsView` shows (a new listing or reserve).
	pub fn changes_assets(&self) -> bool {
		matches!(
			self,
			ClobEvent::MarketCreated { .. } | ClobEvent::ReserveFunded { .. }
		)
	}
}

/// One block's Clob events in block order, and whether its assets may have changed: a
/// change to a token, `MarketCreated`, or `ReserveFunded`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockEvents {
	/// The block's events, in block order.
	pub clob: Vec<ClobEvent>,
	/// Whether `AssetsView` may differ from the block before.
	pub assets_changed: bool,
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_cover_every_variant_once() {
		let mut names = CLOB_EVENT_NAMES.to_vec();
		names.sort_unstable();
		names.dedup();
		assert_eq!(names.len(), CLOB_EVENT_NAMES.len());
		let unfrozen = ClobEvent::Unfrozen { epoch: 1 };
		assert_eq!(unfrozen.name(), "Unfrozen");
		assert!(!unfrozen.changes_assets());
		let funded = ClobEvent::ReserveFunded {
			who: AccountId([1; 20]),
			asset: AssetKind::Native,
			amount: 1,
		};
		assert!(funded.changes_assets());
	}
}
