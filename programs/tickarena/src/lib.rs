//! TickArena — Play the Market on MagicBlock Ephemeral Rollups.
//!
//! A 30-second SOL/USD up/down arena. The arena PDA is created on Solana
//! devnet, delegated to a MagicBlock Ephemeral Rollup validator, picks and
//! settlements run gasless on the rollup reading the MagicBlock real-time
//! Pyth Lazer SOL/USD feed account, and the final score commits back to the
//! base layer on undelegate.
//!
//! Instructions (1-byte tag):
//!   0 Initialize          base layer: create arena PDA ["arena", authority]
//!   1 Delegate            base layer: delegate arena to ER validator
//!   2 Pick { direction }  ER: lock entry price from oracle feed
//!   3 Settle              ER: compare oracle price, update score/streak
//!   4 CommitAndUndelegate ER: commit state back + undelegate
//!   5 UndelegateCallback  base layer: delegation-program callback
//!                         (discriminator [196,28,41,206,48,37,51,167])

use ephemeral_rollups_sdk::cpi::{
    delegate_account, undelegate_account, DelegateAccounts, DelegateConfig,
};
use ephemeral_rollups_sdk::ephem::commit_and_undelegate_accounts;
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    clock::Clock,
    entrypoint,
    entrypoint::ProgramResult,
    msg,
    program::invoke_signed,
    program_error::ProgramError,
    pubkey::Pubkey,
    rent::Rent,
    sysvar::Sysvar,
};

/// MagicBlock pricing oracle program (owner of feed accounts on the ER).
pub const PRICE_ORACLE_PROGRAM_ID: Pubkey =
    solana_program::pubkey!("PriCems5tHihc6UDXDjzjeawomAwBduWMGAi8ZUjppd");
/// SOL/USD feed account: deriveFeedAddress("6") on the pricing oracle.
pub const SOL_USD_FEED: Pubkey =
    solana_program::pubkey!("ENYwebBThHzmzwPLAQvCucUTsjyfBSZdD9ViXksS4jPu");
/// Devnet US ER validator (validator 2.0, devnet-us.magicblock.app).
pub const ER_VALIDATOR: Pubkey =
    solana_program::pubkey!("MUS3hc9TCw4cGC12vHNoYcCGzJG1txjgQLZWVoeNHNd");

pub const ARENA_SEED: &[u8] = b"arena";
pub const STATE_LEN: usize = 128;
const MAGIC: &[u8; 4] = b"TICK";
// State layout (little-endian):
//  0..4   magic "TICK"
//  4..36  authority
// 36..44  round u64
// 44..52  entry_price i64 (raw, exponent -8)
// 52      direction u8 (1 = up, 2 = down)
// 53      active u8
// 54..62  score i64
// 62..66  streak u32
// 66..70  wins u32
// 70..74  losses u32
// 74..82  last_price i64
// 82..90  updated_slot u64

entrypoint!(process_instruction);

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    // Undelegation callback from the delegation program (8-byte discriminator).
    if instruction_data.len() >= 8
        && instruction_data[..8] == [196, 28, 41, 206, 48, 37, 51, 167]
    {
        return undelegate_callback(program_id, accounts, &instruction_data[8..]);
    }
    let (tag, rest) = instruction_data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    match tag {
        0 => initialize(program_id, accounts),
        1 => delegate(program_id, accounts),
        2 => pick(accounts, rest),
        3 => settle(accounts),
        4 => commit_and_undelegate(accounts),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}

fn arena_pda(program_id: &Pubkey, authority: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[ARENA_SEED, authority.as_ref()], program_id)
}

fn initialize(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let it = &mut accounts.iter();
    let payer = next_account_info(it)?;
    let arena = next_account_info(it)?;
    let system = next_account_info(it)?;
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let (expected, bump) = arena_pda(program_id, payer.key);
    if *arena.key != expected {
        return Err(ProgramError::InvalidSeeds);
    }
    if arena.data_len() > 0 {
        return Err(ProgramError::AccountAlreadyInitialized);
    }
    let rent = Rent::get()?;
    let lamports = rent.minimum_balance(STATE_LEN);
    // SystemProgram::CreateAccount, built manually (discriminator 0).
    let mut ix_data = Vec::with_capacity(52);
    ix_data.extend_from_slice(&0u32.to_le_bytes());
    ix_data.extend_from_slice(&lamports.to_le_bytes());
    ix_data.extend_from_slice(&(STATE_LEN as u64).to_le_bytes());
    ix_data.extend_from_slice(program_id.as_ref());
    let create_ix = solana_program::instruction::Instruction {
        program_id: *system.key,
        accounts: vec![
            solana_program::instruction::AccountMeta::new(*payer.key, true),
            solana_program::instruction::AccountMeta::new(*arena.key, true),
        ],
        data: ix_data,
    };
    invoke_signed(
        &create_ix,
        &[payer.clone(), arena.clone(), system.clone()],
        &[&[ARENA_SEED, payer.key.as_ref(), &[bump]]],
    )?;
    let mut data = arena.try_borrow_mut_data()?;
    data[0..4].copy_from_slice(MAGIC);
    data[4..36].copy_from_slice(payer.key.as_ref());
    msg!("TickArena initialized for {}", payer.key);
    Ok(())
}

fn delegate(program_id: &Pubkey, accounts: &[AccountInfo]) -> ProgramResult {
    let it = &mut accounts.iter();
    let payer = next_account_info(it)?;
    let arena = next_account_info(it)?;
    let owner_program = next_account_info(it)?;
    let buffer = next_account_info(it)?;
    let delegation_record = next_account_info(it)?;
    let delegation_metadata = next_account_info(it)?;
    let delegation_program = next_account_info(it)?;
    let system = next_account_info(it)?;
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let (expected, _) = arena_pda(program_id, payer.key);
    if *arena.key != expected || owner_program.key != program_id {
        return Err(ProgramError::InvalidSeeds);
    }
    delegate_account(
        DelegateAccounts {
            payer,
            pda: arena,
            owner_program,
            buffer,
            delegation_record,
            delegation_metadata,
            delegation_program,
            system_program: system,
        },
        &[ARENA_SEED, payer.key.as_ref()],
        DelegateConfig {
            commit_frequency_ms: 10_000,
            validator: Some(ER_VALIDATOR),
        },
    )?;
    msg!("TickArena delegated to ER validator {}", ER_VALIDATOR);
    Ok(())
}

/// Read SOL/USD raw price (exponent -8) from the MagicBlock oracle feed.
/// Feed layout matches Pyth PriceUpdateV2; price i64 at offset 73.
fn read_sol_usd(feed: &AccountInfo) -> Result<i64, ProgramError> {
    if *feed.key != SOL_USD_FEED || *feed.owner != PRICE_ORACLE_PROGRAM_ID {
        return Err(ProgramError::InvalidAccountData);
    }
    let data = feed.try_borrow_data()?;
    if data.len() < 81 {
        return Err(ProgramError::InvalidAccountData);
    }
    let raw = i64::from_le_bytes(data[73..81].try_into().unwrap());
    if raw <= 0 {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(raw)
}

fn check_arena(arena: &AccountInfo, authority: &Pubkey) -> ProgramResult {
    let data = arena.try_borrow_data()?;
    if data.len() < STATE_LEN || &data[0..4] != MAGIC {
        return Err(ProgramError::UninitializedAccount);
    }
    if &data[4..36] != authority.as_ref() {
        return Err(ProgramError::IllegalOwner);
    }
    Ok(())
}

fn pick(accounts: &[AccountInfo], rest: &[u8]) -> ProgramResult {
    let it = &mut accounts.iter();
    let authority = next_account_info(it)?;
    let arena = next_account_info(it)?;
    let feed = next_account_info(it)?;
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    let direction = *rest.first().ok_or(ProgramError::InvalidInstructionData)?;
    if direction != 1 && direction != 2 {
        return Err(ProgramError::InvalidInstructionData);
    }
    check_arena(arena, authority.key)?;
    let price = read_sol_usd(feed)?;
    let slot = Clock::get()?.slot;
    let mut data = arena.try_borrow_mut_data()?;
    if data[53] == 1 {
        return Err(ProgramError::AccountAlreadyInitialized); // round already active
    }
    let round = u64::from_le_bytes(data[36..44].try_into().unwrap()) + 1;
    data[36..44].copy_from_slice(&round.to_le_bytes());
    data[44..52].copy_from_slice(&price.to_le_bytes());
    data[52] = direction;
    data[53] = 1;
    data[74..82].copy_from_slice(&price.to_le_bytes());
    data[82..90].copy_from_slice(&slot.to_le_bytes());
    msg!("round {} pick {} @ {}", round, direction, price);
    Ok(())
}

fn settle(accounts: &[AccountInfo]) -> ProgramResult {
    let it = &mut accounts.iter();
    let authority = next_account_info(it)?;
    let arena = next_account_info(it)?;
    let feed = next_account_info(it)?;
    if !authority.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    check_arena(arena, authority.key)?;
    let price = read_sol_usd(feed)?;
    let slot = Clock::get()?.slot;
    let mut data = arena.try_borrow_mut_data()?;
    if data[53] != 1 {
        return Err(ProgramError::UninitializedAccount); // no active round
    }
    let entry = i64::from_le_bytes(data[44..52].try_into().unwrap());
    let direction = data[52];
    let won = (direction == 1 && price > entry) || (direction == 2 && price < entry);
    let mut score = i64::from_le_bytes(data[54..62].try_into().unwrap());
    let mut streak = u32::from_le_bytes(data[62..66].try_into().unwrap());
    let mut wins = u32::from_le_bytes(data[66..70].try_into().unwrap());
    let mut losses = u32::from_le_bytes(data[70..74].try_into().unwrap());
    if won {
        streak += 1;
        wins += 1;
        score += 100 + (streak as i64 - 1) * 25;
    } else {
        streak = 0;
        losses += 1;
        score -= 50;
    }
    data[53] = 0;
    data[54..62].copy_from_slice(&score.to_le_bytes());
    data[62..66].copy_from_slice(&streak.to_le_bytes());
    data[66..70].copy_from_slice(&wins.to_le_bytes());
    data[70..74].copy_from_slice(&losses.to_le_bytes());
    data[74..82].copy_from_slice(&price.to_le_bytes());
    data[82..90].copy_from_slice(&slot.to_le_bytes());
    msg!("settled won={} score={} streak={}", won, score, streak);
    Ok(())
}

fn commit_and_undelegate(accounts: &[AccountInfo]) -> ProgramResult {
    let it = &mut accounts.iter();
    let payer = next_account_info(it)?;
    let arena = next_account_info(it)?;
    let magic_context = next_account_info(it)?;
    let magic_program = next_account_info(it)?;
    if !payer.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }
    commit_and_undelegate_accounts(payer, vec![arena], magic_context, magic_program, None)?;
    msg!("TickArena commit + undelegate scheduled");
    Ok(())
}

/// Delegation program calls this on the base layer to hand ownership back.
/// Payload after the discriminator is the PDA seeds (borsh Vec<Vec<u8>>).
fn undelegate_callback(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    payload: &[u8],
) -> ProgramResult {
    let it = &mut accounts.iter();
    let arena = next_account_info(it)?;
    let buffer = next_account_info(it)?;
    let payer = next_account_info(it)?;
    let system = next_account_info(it)?;
    // Parse borsh Vec<Vec<u8>> seeds.
    let mut off = 0usize;
    let read_u32 = |b: &[u8], off: &mut usize| -> Result<u32, ProgramError> {
        if *off + 4 > b.len() {
            return Err(ProgramError::InvalidInstructionData);
        }
        let v = u32::from_le_bytes(b[*off..*off + 4].try_into().unwrap());
        *off += 4;
        Ok(v)
    };
    let count = read_u32(payload, &mut off)? as usize;
    let mut seeds: Vec<Vec<u8>> = Vec::with_capacity(count);
    for _ in 0..count {
        let len = read_u32(payload, &mut off)? as usize;
        if off + len > payload.len() {
            return Err(ProgramError::InvalidInstructionData);
        }
        seeds.push(payload[off..off + len].to_vec());
        off += len;
    }
    undelegate_account(arena, program_id, buffer, payer, system, seeds)?;
    msg!("TickArena undelegated, state restored");
    Ok(())
}
