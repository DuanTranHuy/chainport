//! What one chain allows: batch sizes, timings, and what a batch costs a block.

/// How long the chain lets something wait, in its own unit of time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeout {
	/// A number of blocks.
	Blocks(u32),
	/// A number of seconds.
	Seconds(u32),
}

impl Timeout {
	/// The number alone, for wire fields that do not name the unit.
	pub fn length(self) -> u32 {
		match self {
			Timeout::Blocks(length) | Timeout::Seconds(length) => length,
		}
	}

	/// When a wait that began in block `block`, at Unix second `at_s`, is over: a block number
	/// or a Unix second.
	pub fn deadline(self, block: u32, at_s: u64) -> u32 {
		match self {
			Timeout::Blocks(length) => block.saturating_add(length),
			Timeout::Seconds(length) => {
				u32::try_from(at_s.saturating_add(u64::from(length))).unwrap_or(u32::MAX)
			}
		}
	}
}

/// The chain's limits, read when the engine starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainLimits {
	/// The most deltas one batch may carry.
	pub max_deltas: u32,
	/// The most withdraw answers one batch may carry.
	pub max_withdrawals: u32,
	/// After which an unanswered withdraw request may be forced. Its unit is the unit of every
	/// deadline of this chain (`ChainMode::Draining`).
	pub withdraw_timeout: Timeout,
	/// Blocks a submitted batch stays valid for, from the block it was built at (`era`). Past
	/// them the settler gives the batch up and builds again, so this must be a lifetime the
	/// chain enforces. `u64::MAX` when a transaction never expires: the settler then waits for
	/// the watch to say what became of it.
	pub tx_lifetime_blocks: u64,
	/// The most batches that may be unresolved at once. An adapter that keeps the batch it sent
	/// in an `UnresolvedStore` has room for one.
	pub max_unresolved: usize,
	/// The chain's block time.
	pub block_ms: u64,
	/// New orders wait once the newest final block is older than this, by its own timestamp.
	/// `None` never holds them for it.
	pub max_head_age_ms: Option<u64>,
	/// What settling a batch costs a block.
	pub batch_cost: BatchCost,
}

/// What settling a batch costs a block, in the chain's own unit: linear in the batch's deltas
/// and withdraw answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchCost {
	/// The cost of a batch with no deltas and no withdraw answers.
	pub base: u64,
	/// The cost each delta adds.
	pub per_delta: u64,
	/// The cost each withdraw answer adds.
	pub per_withdrawal: u64,
	/// The units a millisecond of block time holds.
	pub per_ms: u64,
}

impl BatchCost {
	/// The cost of a batch with that many deltas and withdraw answers.
	pub fn of(&self, deltas: usize, withdrawals: usize) -> u64 {
		let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
		self.base
			.saturating_add(self.per_delta.saturating_mul(count(deltas)))
			.saturating_add(self.per_withdrawal.saturating_mul(count(withdrawals)))
	}

	/// The cost that fits `ms` milliseconds of block time.
	pub fn budget(&self, ms: u64) -> u64 {
		ms.saturating_mul(self.per_ms)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn deadlines_count_in_the_chains_unit() {
		assert_eq!(Timeout::Blocks(600).deadline(7, 1_700_000_000), 607);
		assert_eq!(
			Timeout::Seconds(600).deadline(7, 1_700_000_000),
			1_700_000_600
		);
		assert_eq!(Timeout::Seconds(1).deadline(7, u64::MAX), u32::MAX);
		assert_eq!(Timeout::Blocks(1).deadline(u32::MAX, 0), u32::MAX);
		assert_eq!(Timeout::Seconds(9).length(), 9);
	}

	#[test]
	fn cost_is_linear_and_saturates() {
		let cost = BatchCost {
			base: 5,
			per_delta: 3,
			per_withdrawal: 7,
			per_ms: 10,
		};
		assert_eq!(cost.of(0, 0), 5);
		assert_eq!(cost.of(2, 3), 5 + 6 + 21);
		assert_eq!(cost.of(usize::MAX, 1), u64::MAX);
		assert_eq!(cost.budget(4), 40);
		assert_eq!(cost.budget(u64::MAX), u64::MAX);
	}
}
