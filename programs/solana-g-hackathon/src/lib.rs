use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::{create, Create, AssociatedToken},
    token::{burn, initialize_mint, mint_to, Burn, InitializeMint, MintTo, Token},
};


declare_id!("A7t8uKBCu8BA49Y6G3PN6T1cQyjKEddhTEN333G3sHEB");

#[program]
pub mod solana_g_hackathon {
    use super::*;

    /// One-time initialization of the Fund:
    /// 1) Creates the `Fund` account.
    /// 2) Uses CPI to initialize the `$SMMA` mint (owned by SPL Token program).
    /// 3) Sets the PDA as mint authority for `$SMMA`.
    pub fn initialize_fund(ctx: Context<InitializeFund>) -> Result<()> {
        let fund = &mut ctx.accounts.fund;

        // Derive the PDA for mint authority
        let (pda, bump) = Pubkey::find_program_address(&[b"mint-authority"], ctx.program_id);

        // Initialize the mint via CPI
        let cpi_ctx = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            InitializeMint {
                mint: ctx.accounts.smma_mint.to_account_info(),
                // This field is required by `InitializeMint` to fetch rent:
                rent: ctx.accounts.rent.to_account_info(),
            },
        );
        // Decimals = 9, authority = pda, no freeze authority
        initialize_mint(cpi_ctx, 9, &pda, None)?;

        // Store data in the Fund
        fund.authority = ctx.accounts.authority.key();
        fund.smma_mint = ctx.accounts.smma_mint.key();
        fund.treasury = ctx.accounts.treasury.key();
        fund.total_deposited = 0;
        fund.total_minted = 0;
        fund.mint_authority_bump = bump;

        Ok(())
    }

    /// Deposit SOL into the treasury in exchange for `$SMMA`.
    pub fn deposit(ctx: Context<Deposit>, lamports: u64) -> Result<()> {
        let fund = &mut ctx.accounts.fund;

        // 1) Transfer lamports from user to treasury
        let ix = anchor_lang::system_program::Transfer {
            from: ctx.accounts.depositor.to_account_info(),
            to: ctx.accounts.treasury.to_account_info(),
        };
        anchor_lang::system_program::transfer(
            CpiContext::new(ctx.accounts.system_program.to_account_info(), ix),
            lamports,
        )?;

        // 2) Calculate how many tokens to mint
        let current_total_deposited = fund.total_deposited;
        let current_total_minted = fund.total_minted;
        let mint_amount = if current_total_minted == 0 {
            lamports
        } else {
            let price = current_total_deposited as f64 / current_total_minted as f64;
            (lamports as f64 / price) as u64
        };

        // 3) Create user's ATA if it doesn't exist
        //    In Anchor 0.30, `associated_token::Create` does not have `rent`.
        let depositor_ata_info = ctx.accounts.depositor_smma_ata.to_account_info();
        if depositor_ata_info.data_is_empty() {
            let cpi_ctx = CpiContext::new(
                ctx.accounts.associated_token_program.to_account_info(),
                Create {
                    payer: ctx.accounts.depositor.to_account_info(),
                    associated_token: depositor_ata_info,
                    authority: ctx.accounts.depositor.to_account_info(),
                    mint: ctx.accounts.smma_mint.to_account_info(),
                    system_program: ctx.accounts.system_program.to_account_info(),
                    token_program: ctx.accounts.token_program.to_account_info(),
                },
            );
            create(cpi_ctx)?;
        }

        // 4) Mint `$SMMA` using the PDA
        let seeds = &[b"mint-authority".as_ref(), &[fund.mint_authority_bump]];
        let signer_seeds = &[&seeds[..]];

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            MintTo {
                mint: ctx.accounts.smma_mint.to_account_info(),
                to: ctx.accounts.depositor_smma_ata.to_account_info(),
                authority: ctx.accounts.mint_authority.to_account_info(),
            },
            signer_seeds,
        );
        mint_to(cpi_ctx, mint_amount)?;

        // 5) Update Fund state
        fund.total_deposited = fund
            .total_deposited
            .checked_add(lamports)
            .ok_or(FundError::Overflow)?;
        fund.total_minted = fund
            .total_minted
            .checked_add(mint_amount)
            .ok_or(FundError::Overflow)?;

        Ok(())
    }

    /// Withdraw SOL by burning `$SMMA`.
    pub fn withdraw(ctx: Context<Withdraw>, burn_amount: u64) -> Result<()> {
        let fund = &mut ctx.accounts.fund;
        require!(fund.total_minted > 0, FundError::NothingToWithdraw);

        // price = total_deposited / total_minted
        let price = fund.total_deposited as f64 / fund.total_minted as f64;
        let lamports_owed = (burn_amount as f64 * price) as u64;

        // 1) Burn the user's `$SMMA`.
        let cpi_ctx = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            Burn {
                from: ctx.accounts.depositor_smma_ata.to_account_info(),
                mint: ctx.accounts.smma_mint.to_account_info(),
                authority: ctx.accounts.depositor.to_account_info(),
            },
        );
        burn(cpi_ctx, burn_amount)?;

        // 2) Transfer lamports from treasury to user
        **ctx.accounts.treasury.to_account_info().try_borrow_mut_lamports()? -= lamports_owed;
        **ctx.accounts.depositor.to_account_info().try_borrow_mut_lamports()? += lamports_owed;

        // 3) Update Fund state
        fund.total_deposited = fund
            .total_deposited
            .checked_sub(lamports_owed)
            .ok_or(FundError::Overflow)?;
        fund.total_minted = fund
            .total_minted
            .checked_sub(burn_amount)
            .ok_or(FundError::Overflow)?;

        Ok(())
    }
}

/// Main Fund account, discriminated by Anchor.
#[account]
pub struct Fund {
    pub authority: Pubkey,
    pub smma_mint: Pubkey,
    pub treasury: Pubkey,
    pub total_deposited: u64,
    pub total_minted: u64,
    pub mint_authority_bump: u8,
}

#[derive(Accounts)]
pub struct InitializeFund<'info> {
    #[account(init, payer = authority, space = 8 + std::mem::size_of::<Fund>())]
    pub fund: Account<'info, Fund>,

    /// CHECK: We'll manually init as a token mint via CPI in the instruction.
    /// Must be created with `SystemProgram::create_account`, owned by token_program, 82 bytes, rent-exempt.
    #[account(mut)]
    pub smma_mint: UncheckedAccount<'info>,

    /// CHECK: PDA that will serve as the mint authority.
    #[account(seeds = [b"mint-authority"], bump)]
    pub mint_authority: UncheckedAccount<'info>,

    /// CHECK: System-owned account to store SOL.
    #[account(mut)]
    pub treasury: UncheckedAccount<'info>,

    #[account(mut)]
    pub authority: Signer<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub fund: Account<'info, Fund>,

    /// CHECK: Must be owned by token_program, 82 bytes.
    #[account(mut)]
    pub smma_mint: UncheckedAccount<'info>,

    /// CHECK: The PDA that signs for minting.
    #[account(seeds = [b"mint-authority"], bump = fund.mint_authority_bump)]
    pub mint_authority: UncheckedAccount<'info>,

    /// CHECK: System-owned SOL treasury.
    #[account(mut)]
    pub treasury: UncheckedAccount<'info>,

    #[account(mut)]
    pub depositor: Signer<'info>,

    /// CHECK: Associated token address for (depositor, smma_mint). Created if empty.
    #[account(mut)]
    pub depositor_smma_ata: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub fund: Account<'info, Fund>,

    /// CHECK: Must be owned by token_program, 82 bytes.
    #[account(mut)]
    pub smma_mint: UncheckedAccount<'info>,

    /// CHECK: The user's $SMMA token account.
    #[account(mut)]
    pub depositor_smma_ata: UncheckedAccount<'info>,

    #[account(mut)]
    pub depositor: Signer<'info>,

    /// CHECK: System-owned SOL treasury.
    #[account(mut)]
    pub treasury: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
}

#[error_code]
pub enum FundError {
    #[msg("Arithmetic operation overflowed.")]
    Overflow,
    #[msg("No tokens to withdraw (total minted is zero).")]
    NothingToWithdraw,
}
