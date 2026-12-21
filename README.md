# TickArena — Play the Market on MagicBlock

**Solana Blitz V11 entry** (theme: *Play the Market*). 30-second SOL/USD
up-or-down rounds priced by the MagicBlock real-time Pyth Lazer oracle feed
inside an Ephemeral Rollup. Gasless picks and settlements on the rollup,
score committed back to Solana.

- **Live demo:** https://abogobo-ai.github.io/tickarena/
- **Program (devnet):** `3ZJEQtorPAsuQfJ6Y3ZqkZHe7bi1V7v8WWnq4eDJip8M (deploy pending devnet faucet)`
- **Explorer proof:** see [Proof](#proof-devnet) below

## Why Ephemeral Rollups

A 30-second market game needs a price tick and a state update every second.
On the base layer that means a fee and ~400ms finality per action. TickArena
delegates the arena account to a MagicBlock ER validator: picks and
settlements execute gasless at rollup latency, reading the oracle feed
account that only updates inside the ER, and the final score commits back to
Solana on undelegate. The market *is* the game loop — that only works
real-time.

## Architecture

```
Solana devnet (base)                MagicBlock ER (devnet-us)
─────────────────────               ──────────────────────────
Initialize arena PDA  ──Delegate──▶ arena account (delegated)
["arena", authority]                Pick(direction)  ─┐ reads SOL/USD feed
                                    Settle           ─┘ ENYwebBT…S4jPu
score committed     ◀─CommitAnd──   (owner PriCems5…jppd, i64 @73, exp −8)
                    Undelegate
```

Program instructions (`programs/tickarena/src/lib.rs`, native Rust +
`ephemeral-rollups-sdk` 0.20):

| Tag | Instruction | Layer | What it does |
|---|---|---|---|
| 0 | Initialize | base | create arena PDA, 128-byte state |
| 1 | Delegate | base | CPI delegation program, validator `MUS3hc9T…Nd` (devnet-us), 10s commit frequency |
| 2 | Pick | ER | lock direction + entry price from oracle feed |
| 3 | Settle | ER | compare oracle price, score += 100 + streak bonus, or −50 |
| 4 | CommitAndUndelegate | ER | `MagicIntentBundleBuilder` commit + undelegate |
| — | Undelegate callback | base | delegation-program discriminator, restores buffered state |

The web demo (`app/index.html`, zero dependencies) polls the same ER oracle
feed account over JSON-RPC (`getAccountInfo`, price i64 at offset 73,
exponent −8) across the devnet ER regions, charts it, and runs the identical
30-second round/scoring rules. If ER RPC is unreachable from the viewer's
network it falls back to clearly-labelled simulator ticks — never presented
as oracle data.

## Run it

```bash
# demo
npx serve app            # or open app/index.html

# build program
cargo build-sbf --manifest-path programs/tickarena/Cargo.toml

# devnet proof (free airdrop, initialize + delegate)
npm install
PROGRAM_ID=<deployed id> node scripts/proof.mjs
```

## Proof (devnet)

Deploy + initialize + delegate transactions pending devnet SOL faucet (airdrop rate-limited 21 Dec; faucet.solana.com needs GitHub sign-in). Program builds clean: `cargo build-sbf` OK, 151 KB .so, program id above. Run `solana program deploy target/deploy/tickarena.so` then `PROGRAM_ID=3ZJEQtorPAsuQfJ6Y3ZqkZHe7bi1V7v8WWnq4eDJip8M node scripts/proof.mjs` once the deploy wallet `CRwSbVAtRyxcj83mgwoJHcnPTbEnq3QxcN19LxizBA68` holds ~2.5 devnet SOL.

## Stack

Solana devnet · MagicBlock Ephemeral Rollups (delegation, commit/undelegate,
real-time Pyth Lazer oracle) · Rust native program · vanilla JS demo.
No mainnet funds, no fees for players on the rollup.
