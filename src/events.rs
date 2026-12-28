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
	OperatorSet {
		operator: Option<AccountId>,
	},
	FeeAccountSet {
		account: AccountId,
	},
	MarketCreated {
		id: MarketId,
		config: MarketConfig,
		initial_price_ticks: u64,
		base_amount: u128,
		quote_amount: u128,
		base_credited: u128,
		quote_credited: u128,
	},
	MarketUpdated {
		id: MarketId,
		config: MarketConfig,
	},
	Deposited {
		who: AccountId,
		asset: AssetKind,
		amount: u128,
	},
	WithdrawRequested {
		id: WithdrawId,
		who: AccountId,
		asset: AssetKind,
		amount: u128,
	},
	BatchSettled {
		epoch: Epoch,
		batch_id: u64,
		seq_end: u64,
		inputs_root: [u8; 32],
		fills_root: [u8; 32],
	},
	Withdrawn {
		id: WithdrawId,
		who: AccountId,
		asset: AssetKind,
		amount: u128,
	},
	WithdrawRejected {
		id: WithdrawId,
	},
	WithdrawFailed {
		id: WithdrawId,
	},
	ModeChanged {
		mode: ChainMode,
	},
	Unfrozen {
		epoch: Epoch,
	},
	EmergencyWithdrawn {
		who: AccountId,
		asset: AssetKind,
		amount: u128,
	},
	StaleWithdrawReaped {
		id: WithdrawId,
	},
	TreasurySet {
		account: AccountId,
	},
	ReserveFunded {
		who: AccountId,
		asset: AssetKind,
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
	pub clob: Vec<ClobEvent>,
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
