use super::*;
use crate::{
	fake::{FakeCluster, Lost},
	signed::tests::signed,
};

fn dearer(batch: &SignedBatch) -> SignedBatch {
	let mut more = batch.clone();
	more.signed.push(vec![8; 5]);
	more
}

async fn opened() -> (Arc<FakeCluster>, SharedSlot, SavedBatch) {
	let cluster = Arc::new(FakeCluster::default());
	let slot = SharedSlot::new(cluster.clone(), cluster.lead());
	let saved = slot.open(signed(1, 5)).await.unwrap();
	(cluster, slot, saved)
}

fn says(error: IntentError) -> ChainError {
	ChainError::Intent(error)
}

#[tokio::test]
async fn one_batch_is_open_and_only_the_leader_touches_it() {
	let (cluster, slot, saved) = opened().await;
	assert_eq!(slot.check_send(saved.revision).await, Ok(()));
	assert_eq!(
		slot.open(signed(2, 6)).await,
		Err(says(IntentError::Occupied))
	);
	let stale = IntentError::Stale {
		open: saved.revision,
	};
	assert_eq!(slot.check_send(9).await, Err(says(stale)));

	let next = SharedSlot::new(cluster.clone(), cluster.lead());
	for old in [
		slot.load().await.map(drop),
		slot.check_send(saved.revision).await,
		slot.open(signed(2, 6)).await.map(drop),
		Held::new(slot.clone(), &saved)
			.close(vec![])
			.await
			.map(drop),
	] {
		assert_eq!(old, Err(says(IntentError::NotLeader)));
	}
	assert_eq!(next.load().await, Ok(Some(saved)));
}

/// A change whose answer got lost: nothing may be sent until the store says what it holds.
#[tokio::test]
async fn after_an_unknown_outcome_the_store_decides() {
	for lost in [Lost::Answer, Lost::Change] {
		let (cluster, slot, saved) = opened().await;
		let mut held = Held::new(slot.clone(), &saved);
		cluster.lose_next(lost);
		let more = dearer(&saved.batch);
		let unknown = says(IntentError::Unknown);
		assert_eq!(held.append(more.clone()).await, Err(unknown.clone()));
		assert!(unknown.passes());
		assert_eq!(held.sync().await, Err(unknown.clone()));
		assert_eq!(held.check_send().await, Err(unknown));
		cluster.known();
		let now = match lost {
			Lost::Answer => Synced::Changed(more),
			Lost::Change => Synced::Same,
		};
		assert_eq!(held.sync().await, Ok(now));
		assert_eq!(held.check_send().await, Ok(()));
	}
}

/// The end of a batch is told once the store has closed it, and never lost on the way there.
#[tokio::test]
async fn a_close_with_an_unknown_outcome_still_tells_the_end() {
	for lost in [Lost::Answer, Lost::Change] {
		let (cluster, slot, saved) = opened().await;
		let mut held = Held::new(slot, &saved);
		cluster.lose_next(lost);
		let end = vec![TxOutcome::Retracted];
		assert!(held.close(end.clone()).await.is_err());
		assert!(held.sync().await.is_err());
		cluster.known();
		assert_eq!(held.sync().await, Ok(Synced::Closed(end)));
		assert_eq!(cluster.now(), None);
		assert_eq!(held.sync().await, Err(says(IntentError::Gone)));
	}
}

#[tokio::test]
async fn room_counts_versions_and_bytes() {
	let (cluster, slot, saved) = opened().await;
	let room = |versions, bytes| {
		cluster.set_limits(SignedLimits { versions, bytes });
		slot.room(&saved.batch)
	};
	assert_eq!(room(3, 1_000), Room::Free);
	assert_eq!(room(2, 1_000), Room::Last);
	assert_eq!(room(1, 1_000), Room::Full);
	assert_eq!(room(9, 5 + 2 * 69), Room::Free);
	assert_eq!(room(9, 5 + 69), Room::Last);
	assert_eq!(room(9, 5 + 68), Room::Full);
	// A first transaction that does not fit needs a person.
	cluster.plant(None);
	cluster.set_limits(SignedLimits {
		versions: 9,
		bytes: 4,
	});
	let open = slot.open(signed(1, 5)).await;
	assert!(matches!(open, Err(ChainError::Store(_))), "{open:?}");
}
