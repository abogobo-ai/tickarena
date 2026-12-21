// Devnet proof: initialize arena PDA + delegate it to the MagicBlock ER.
// Usage: PROGRAM_ID=<id> node scripts/proof.mjs
// Creates an ephemeral devnet keypair (scripts/devnet-wallet.json, gitignored),
// airdrops devnet SOL (free), then sends Initialize + Delegate transactions.
import { Connection, Keypair, PublicKey, SystemProgram, Transaction,
         TransactionInstruction, sendAndConfirmTransaction } from "@solana/web3.js";
import { DELEGATION_PROGRAM_ID, delegationRecordPdaFromDelegatedAccount,
         delegationMetadataPdaFromDelegatedAccount,
         delegateBufferPdaFromDelegatedAccountAndOwnerProgram } from "@magicblock-labs/ephemeral-rollups-sdk";
import fs from "node:fs";

const PROGRAM_ID = new PublicKey(process.env.PROGRAM_ID);
const conn = new Connection("https://api.devnet.solana.com", "confirmed");

// Poll confirmation over HTTP (WebSocket may be unavailable behind proxies).
async function sendAndPoll(tx, signers) {
  const sig = await conn.sendTransaction(tx, signers, { preflightCommitment: "confirmed" });
  for (let i = 0; i < 90; i++) {
    const { value } = await conn.getSignatureStatuses([sig], { searchTransactionHistory: true });
    const st = value[0];
    if (st?.err) throw new Error("tx failed " + sig + " " + JSON.stringify(st.err));
    if (st && (st.confirmationStatus === "confirmed" || st.confirmationStatus === "finalized")) return sig;
    await new Promise(r => setTimeout(r, 2000));
  }
  throw new Error("tx not confirmed in 180s: " + sig);
}

const walletPath = new URL("./devnet-wallet.json", import.meta.url);
let payer;
if (fs.existsSync(walletPath)) {
  payer = Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync(walletPath))));
} else {
  payer = Keypair.generate();
  fs.writeFileSync(walletPath, JSON.stringify([...payer.secretKey]));
}
console.log("payer", payer.publicKey.toBase58());

let bal = await conn.getBalance(payer.publicKey);
if (bal < 0.2e9) {
  console.log("airdropping devnet SOL…");
  const sig = await conn.requestAirdrop(payer.publicKey, 2e9);
  await conn.confirmTransaction(sig, "confirmed");
  bal = await conn.getBalance(payer.publicKey);
}
console.log("balance SOL", bal / 1e9);

const [arena] = PublicKey.findProgramAddressSync(
  [Buffer.from("arena"), payer.publicKey.toBuffer()], PROGRAM_ID);
console.log("arena PDA", arena.toBase58());

const existing = await conn.getAccountInfo(arena);
if (!existing) {
  const ix = new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [
      { pubkey: payer.publicKey, isSigner: true, isWritable: true },
      { pubkey: arena, isSigner: false, isWritable: true },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data: Buffer.from([0]),
  });
  const sig = await sendAndPoll(new Transaction().add(ix), [payer]);
  console.log("initialize tx", sig);
} else {
  console.log("arena already exists, owner", existing.owner.toBase58());
}

const info = await conn.getAccountInfo(arena);
if (info.owner.equals(PROGRAM_ID)) {
  const buffer = delegateBufferPdaFromDelegatedAccountAndOwnerProgram(arena, PROGRAM_ID);
  const ix = new TransactionInstruction({
    programId: PROGRAM_ID,
    keys: [
      { pubkey: payer.publicKey, isSigner: true, isWritable: true },
      { pubkey: arena, isSigner: false, isWritable: true },
      { pubkey: PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: buffer, isSigner: false, isWritable: true },
      { pubkey: delegationRecordPdaFromDelegatedAccount(arena), isSigner: false, isWritable: true },
      { pubkey: delegationMetadataPdaFromDelegatedAccount(arena), isSigner: false, isWritable: true },
      { pubkey: DELEGATION_PROGRAM_ID, isSigner: false, isWritable: false },
      { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
    ],
    data: Buffer.from([1]),
  });
  const sig = await sendAndPoll(new Transaction().add(ix), [payer]);
  console.log("delegate tx", sig);
} else {
  console.log("arena already delegated, owner", info.owner.toBase58());
}

const after = await conn.getAccountInfo(arena);
console.log("arena owner now", after.owner.toBase58());
console.log("explorer arena https://explorer.solana.com/address/" + arena.toBase58() + "?cluster=devnet");
