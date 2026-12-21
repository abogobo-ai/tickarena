# Solana Blitz V11 — submission packet (TickArena)

Deadline: **22 Dec 2026 17:00 WIB** (18:00 SGT). Pool $1,000 USDC
(1st $500 / 2nd $250 / 3rd $150 / Wizardio's Choice $100).
Submit: https://build.magicblock.app/?event=18&stage=blitz (login Telegram)

## Form fields (verified 15 Dec from official form; re-check at submit)

- Name / email: xuqing / xunervel@gmail.com
- Country: Indonesia
- Solana wallet (prize): `LEXm6boRy11t5s7UCN8QEMYaBMB1fRLPrTP6X3daPRX`
- Project name: TickArena — Play the Market on MagicBlock
- Description: 30-second SOL/USD up/down arena priced by the MagicBlock
  real-time Pyth Lazer oracle inside an Ephemeral Rollup. Arena PDA on
  Solana devnet delegates to the ER validator; picks/settlements run gasless
  on the rollup reading the oracle feed; score commits back on undelegate.
- Website/demo: https://abogobo-ai.github.io/tickarena/
- GitHub repo: https://github.com/abogobo-ai/tickarena
- Pitch/demo video: https://github.com/abogobo-ai/tickarena/blob/master/tickarena-demo.mp4
- Explorer proof of MagicBlock integration: Deploy + initialize + delegate transactions pending devnet SOL faucet (airdrop rate-limited 21 Dec; faucet.solana.com needs GitHub sign-in). Program builds clean: `cargo build-sbf` OK, 151 KB .so, program id above. Run `solana program deploy target/deploy/tickarena.so` then `PROGRAM_ID=3ZJEQtorPAsuQfJ6Y3ZqkZHe7bi1V7v8WWnq4eDJip8M node scripts/proof.mjs` once the deploy wallet `CRwSbVAtRyxcj83mgwoJHcnPTbEnq3QxcN19LxizBA68` holds ~2.5 devnet SOL.
- X account field: leave blank if optional. **If X is required at submit,
  STOP — do not submit** (account suspended; gate fails).

## Status checks

- 20 Dec early + 21 Dec ~07:52 WIB: public page still showed
  "No open events to submit to right now" (search index once showed V11 live
  with countdown). Form may flip open only after Telegram login, or nearer
  deadline. Parent agent must open it in the live browser with Telegram
  @bublegummyx and submit before 22 Dec 17:00 WIB.
- No payment/deposit/KYC anywhere in this entry. Devnet only.
