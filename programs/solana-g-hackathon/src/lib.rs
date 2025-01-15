use anchor_lang::prelude::*;

declare_id!("BzRPUDW9bbH7TuzHUGmfgjRxY4PMSysYC9FuzjdP4iqt");

#[program]
pub mod solana_g_hackathon {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        msg!("Greetings from: {:?}", ctx.program_id);
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize {}
