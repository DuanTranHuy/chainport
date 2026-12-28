# chainport

The boundary between a central limit order book (CLOB) engine and the chain it settles on. The
engine reads and settles only through the traits and types of this crate, and an adapter crate
implements them for one kind of chain.

## What an adapter implements

- `ChainAdapter`: one connection to a chain, cheap to clone. It is asked to:
  - `connect`, and refuse a chain that is not the configured one or whose custody code it does
    not know;
  - give the operator account of an `OperatorKey` (`operator_account`);
  - hand out its `ChainSource` (`source`) and its `SettlementChain`: `settlement` for an engine
    alone, `shared_settlement` for several machines that use one operator key;
  - report the `ChainLimits` (`limits`), the EIP-712 `ClobDomain` (`domain`), and the native
    token's decimals (`native_decimals`);
  - follow upgrades of the chain's code (`follow_upgrades`).

  `own_to_shared` and `shared_to_own` move a stored batch between the two kinds of settlement.
  Their defaults suit a chain where an engine alone stores no batch.
- `ChainSource`: the reads. Finalized heads (`finalized_head`, `subscribe_finalized`), block
  hashes and times, a block's `ClobEvent`s (`events`) and settled batches (`settle_batches_in`),
  and the `ClobState`, ledger, and assets at a block (`clob_state`, `ledger`, `assets`). Every
  read of a block names its hash. A read that fails or is cut short is an error, never fewer
  events.
- `SettlementChain`: how a batch reaches the chain. It goes out in three steps, `sign`, `save`,
  and `send`, so that nothing is sent that a crash could lose. `unresolved` reports a batch sent
  earlier whose outcome is not known, and `best_blocks` and `best_view` show when to submit. What
  became of a batch is told as `TxOutcome`.

## What the host provides

The engine implements the stores that an adapter writes to:

- `UnresolvedStore`: holds at most one entry, opaque to everyone but the adapter.
- `IntentStore`: the one open batch of all machines, changed and sent only under the current
  leader's `Permit`. An adapter uses it through `SharedSlot`, and a watch through `Held`.

## The `fake` feature

`fake` adds `fake::FakeCluster`, an in-memory `IntentStore` for an adapter's tests. It plays
several leaders, and `fake::Lost` lets the answer to a change, or the change itself, get lost.
There is no fake chain: an adapter is tested against its own kind of chain.

## What is not here

- No chain client (`subxt`, `alloy`, or any other): each adapter brings its own.
- No engine: rendering for clients, halting order intake, and the settler's policy stay in the
  engine. From `clob-engine-core` the crate takes `AccountId`, and from `clob-primitives` the
  batch and market types.

## Licence

Apache-2.0.
