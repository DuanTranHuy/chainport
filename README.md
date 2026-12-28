<p align="center">
  <img src="https://raw.githubusercontent.com/DuanTranHuy/chainport/main/docs/assets/logo.svg" alt="chainport" width="340">
</p>

# chainport

[![Build Status](https://github.com/DuanTranHuy/chainport/actions/workflows/ci.yml/badge.svg)](https://github.com/DuanTranHuy/chainport/actions)
[![crates.io](https://img.shields.io/crates/v/chainport.svg)](https://crates.io/crates/chainport)
[![Documentation](https://docs.rs/chainport/badge.svg)](https://docs.rs/chainport)

This crate is the plug between an exchange and the blockchain that holds its money. The exchange
reads the chain and settles trades through these traits, and never needs to know which chain it is.

It has no chain client of its own. For each kind of chain you write an adapter, and it brings its own
client.

## [Change log](https://github.com/DuanTranHuy/chainport/blob/main/CHANGELOG.md)

## Features

- **Reading:** `ChainSource` gives final blocks, their events, and the balances the chain holds. A
  failed read is an error, never a shorter list.
- **Settling:** `SettlementChain` sends a batch in three steps: sign, save, send. A crash in between
  never loses track of a batch.
- **Clear outcomes:** `TxOutcome` and `Rejection` say what became of a batch, in the same words for
  every chain.
- **Several machines, one key:** `IntentStore` and `SharedSlot` let only the current leader send.
- **Limits:** `ChainLimits` tells how large a batch may be, how long it stays valid, and what it
  costs.
- **Safe keys:** `OperatorKey` is wiped from memory when dropped, and never printed.
- **Testing:** the `fake` feature adds a store in memory that can lose answers when your test says so.
- No `unsafe` code.

It needs Rust 1.88 or later. The matcher is
[`clob-engine-core`](https://github.com/DuanTranHuy/clob-core).

## Usage

Add it to your project:

```sh
cargo add chainport
```

Then write code that works on any chain. This prints every deposit after block `last`:

```rust
use chainport::{ChainError, ChainSource, ClobEvent};
use futures::StreamExt;

async fn print_deposits(chain: &impl ChainSource, mut last: u32) -> Result<(), ChainError> {
    let mut heads = std::pin::pin!(chain.subscribe_finalized());
    while let Some(head) = heads.next().await {
        // A head may skip numbers, so read every block up to it.
        for number in last + 1..=head?.number {
            let hash = chain.block_hash(number).await?.ok_or(ChainError::Missing("a final block"))?;
            for event in chain.events(hash).await?.clob {
                if let ClobEvent::Deposited { who, asset, amount } = event {
                    println!("block {number}: {who:?} deposited {amount} of {asset:?}");
                }
            }
            last = number;
        }
    }
    Ok(())
}
```

To support a chain, implement `ChainAdapter`, `ChainSource`, and `SettlementChain` for it.

## Before you use it for real money

- **Save before you send.** `save` must return only once the batch is on disk. Without that, a crash
  can send the same batch twice or forget it.
- **An outcome you do not know is not a failure.** Wait for the watch to tell, and send nothing else
  meanwhile.
- **Never return fewer events.** If a read is cut short, return an error.
- **Name what you know, refuse the rest.** An answer that the adapter cannot name is `Undecodable`,
  and an upgrade it does not know stops it.

The [documentation](https://docs.rs/chainport) covers writing an adapter, settling, and running
several machines.

## License

Licensed under the [Apache License, Version 2.0](https://github.com/DuanTranHuy/chainport/blob/main/LICENSE).
