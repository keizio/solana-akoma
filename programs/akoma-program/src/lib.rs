use anchor_lang::prelude::*;
use anchor_lang::solana_program::{system_instruction};
use anchor_lang::solana_program::program::invoke;
use anchor_lang::solana_program::pubkey::Pubkey;
use anchor_spl::token::Token;
use mpl_token_metadata::instructions::{CreateMasterEditionV3Cpi, CreateMasterEditionV3CpiAccounts, CreateMasterEditionV3InstructionArgs, CreateMetadataAccountV3Cpi, CreateMetadataAccountV3InstructionArgs, CreateMetadataAccountV3CpiAccounts};
use mpl_token_metadata::types::DataV2;
use anchor_spl::token::{MintTo, FreezeAccount};
use anchor_spl::token;

declare_id!("47oHicyU5HsYDPuzhp447hLvupNgzuMmJZpHaWcgiwiA");

#[program]
pub mod akoma_program {
    use std::str::FromStr;

    use mpl_token_metadata::types::{Collection, Creator};

    use super::*;
    pub fn initialize(ctx: Context<Initialize>, comic_id: String, comic_title: String, collection: Pubkey, treasury: Pubkey) -> Result<()> {
        let owner =Pubkey::from_str("87zq6EQpnvKVPxkLGLTRLhDhDJazepjTBBYtJnSZw7f4").unwrap();
        ctx.accounts.akoma_data.chapters = Vec::new();
        ctx.accounts.akoma_data.comic_name = comic_id;
        ctx.accounts.akoma_data.comic_title = comic_title;
        ctx.accounts.akoma_data.owner = owner;
        ctx.accounts.akoma_data.collection = collection;
        ctx.accounts.akoma_data.treasury = treasury;
        Ok(())
    }
    pub fn edit_detail(ctx: Context<EditDetail>, comic_title: String, collection: Pubkey) -> Result<()> {
      if ctx.accounts.signer.key() != ctx.accounts.akoma_data.owner {
        return err!(Error::Forbidden);
      }
      ctx.accounts.akoma_data.comic_title = comic_title;
      ctx.accounts.akoma_data.collection = collection;
      Ok(())
    }
    pub fn add_treasury_account(ctx: Context<AddTreasury>,treasury: Pubkey) -> Result<()> {
      if ctx.accounts.signer.key() != ctx.accounts.akoma_data.owner {
        return err!(Error::Forbidden);
      }
      ctx.accounts.akoma_data.treasury = treasury;
      Ok(())
    }
    pub fn initialize_buyer(ctx: Context<InitializeBuyer>, comic_id: String) -> Result<()> {
        ctx.accounts.akoma_buyer_data.chapters = Vec::new();
        ctx.accounts.akoma_buyer_data.comic_name = comic_id;
        ctx.accounts.akoma_buyer_data.comic_pda = ctx.accounts.comic.key();
        ctx.accounts.akoma_buyer_data.chapter_pda = ctx.accounts.akoma_data.key();
        ctx.accounts.akoma_buyer_data.owner = ctx.accounts.signer.key().clone();
        Ok(())
    }
    pub fn add_chapter(ctx: Context<AddChapter>, chapter_id: String, uri: String, price: u64) -> Result<()> {
        if chapter_id == "" {
            return err!(Error::ChapterValidation);
        }
        if ctx.accounts.signer.key() != ctx.accounts.akoma_data.owner {
            return err!(Error::Forbidden);
        }

        if ctx.accounts.akoma_data.chapters.iter().find(|&r| r.key == chapter_id).is_some(){
            return err!(Error::ChapterAlreadyExist);
        }
        let storage_account = &mut ctx.accounts.akoma_data;
        storage_account.chapters.push(Chapter{
            price: price,
            uri: uri,
            key: chapter_id
        });
        Ok(())
    }
    pub fn buy_chapter(ctx: Context<BuyChapter>,chapter_id: String) -> Result<()> {
        if chapter_id == "" {
            return err!(Error::ChapterValidation);
        }
        let chapter = ctx.accounts.akoma_data.chapters.iter().find(|&r| r.key == chapter_id);
        if chapter.is_none(){
            return err!(Error::ChapterNotFound);
        }
        let pay_sol_to = ctx.accounts.akoma_data.treasury.key();
        if ctx.accounts.akoma_data.treasury.key() != pay_sol_to{
            return err!(Error::TreasuryAccountInvalid);
        }
        let unwrap_chapter = chapter.unwrap();
        if ctx.accounts.signer.key() != ctx.accounts.akoma_buyer_data.owner {
            return err!(Error::Forbidden);
        }
        if ctx.accounts.akoma_buyer_data.comic_pda != ctx.accounts.comic.key() {
            return err!(Error::InvalidComicPDA);
        }
        if ctx.accounts.akoma_buyer_data.chapter_pda != ctx.accounts.akoma_data.key() {
            return err!(Error::InvalidAkomaPDA);
        }
        let chapter_bought = ctx.accounts.akoma_buyer_data.chapters.iter().find(|&r| r.key == chapter_id);
        if chapter_bought.is_some(){
            return err!(Error::ChapterAlreadyBought);
        }
        if unwrap_chapter.price > 0{
            let transfer_instruction = system_instruction::transfer(&ctx.accounts.signer.key(), &pay_sol_to, unwrap_chapter.price);
            invoke(
                &transfer_instruction,
                &[
                    ctx.accounts.signer.to_account_info(),
                    ctx.accounts.treasury.to_account_info(),
                    ctx.accounts.system_program.to_account_info(),
                ]
            )?;
        }
        //MINT NFT
        let mint_cpi_accounts = MintTo {
            mint: ctx.accounts.mint.to_account_info(),
            to: ctx.accounts.token_account.to_account_info(),
            authority: ctx.accounts.signer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let transfer_ctx = CpiContext::new(cpi_program.clone(), mint_cpi_accounts);
        token::mint_to(transfer_ctx, 1)?;
        let account_info = vec![
            ctx.accounts.master_edition.to_account_info(),
            ctx.accounts.mint.to_account_info(),
            ctx.accounts.signer.to_account_info(),
            ctx.accounts.signer.to_account_info(),
            ctx.accounts.metadata.to_account_info(),
            ctx.accounts.token_metadata_program.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
            ctx.accounts.comic.to_account_info(),
            ctx.accounts.token_account.to_account_info(),
        ];
        // // FREEZE
        let freeze_cpi_accounts = FreezeAccount{
            account:  account_info[9].clone(),
            mint: account_info[1].clone(),
            authority: account_info[2].clone()
        };
        let freeze_ctx = CpiContext::new(cpi_program.clone(), freeze_cpi_accounts);
        token::freeze_account(freeze_ctx,);
        // CREATE METADATA
        let nft_name = [ctx.accounts.akoma_data.comic_title.clone(), unwrap_chapter.key.clone()].join(" : Ch. ");
        let metadata_cpi = CreateMetadataAccountV3Cpi::new(&ctx.accounts.token_metadata_program,CreateMetadataAccountV3CpiAccounts{
            metadata: &account_info[4],
            mint: &account_info[1],
            mint_authority: &account_info[2],
            payer: &account_info[3],
            update_authority: (&account_info[2], true),
            system_program: &account_info[7],
            rent: None,
        }, CreateMetadataAccountV3InstructionArgs{
            data: DataV2 {
                name: nft_name,
                symbol: String::from("AKOMA"),
                uri: [String::from("ipfs://"),unwrap_chapter.uri.clone()].join(""),
                seller_fee_basis_points: 0,
                collection: Some(Collection{
                  key: ctx.accounts.akoma_data.collection.clone(),
                  verified: false,
                }),
                creators: Some(vec![Creator{
                    address: ctx.accounts.akoma_data.owner.clone(),
                    verified: false,
                    share: 100,
                }]),
                uses: None,
            },
            is_mutable: false,
            collection_details: None,
        });
        metadata_cpi.invoke()?;
        // CREATE EDITION
        let args = CreateMasterEditionV3InstructionArgs {
           max_supply: None,
        };
        let create_cpi = CreateMasterEditionV3Cpi::new(&ctx.accounts.token_metadata_program, CreateMasterEditionV3CpiAccounts {
            metadata: &account_info[4],
            edition: &&account_info[0],
            mint: &account_info[1],
            payer: &account_info[3],
            mint_authority: &account_info[2],
            update_authority: &account_info[2],
            token_program: &account_info[6],
            system_program: &account_info[7],
            rent: None
        }, args);
        create_cpi.invoke()?;
        let storage_account = &mut ctx.accounts.akoma_buyer_data;
        storage_account.chapters.push(ChapterBought{
            token_address: account_info[9].key().clone(),
            key: unwrap_chapter.key.clone()
        });
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub comic: UncheckedAccount<'info>,
    #[account(init, payer = signer, space = 8 + Akoma::INIT_SPACE,seeds = [b"chapter-list", comic.key().as_ref()], bump)]
    pub akoma_data: Account<'info, Akoma>,
    #[account(mut)]
    pub signer: Signer<'info>,
    pub system_program: Program<'info, System>,
}
#[derive(Accounts)]
pub struct InitializeBuyer<'info> {
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub comic: UncheckedAccount<'info>,
    pub akoma_data: Account<'info, Akoma>,
    #[account(init, payer = signer, space = 8 + Akoma::INIT_SPACE,seeds = [b"chapter-bought-list", comic.key().as_ref(), signer.key().as_ref()], bump)]
    pub akoma_buyer_data: Account<'info, AkomaBuyer>,
    #[account(mut)]
    pub signer: Signer<'info>,
    pub system_program: Program<'info, System>,
}
#[derive(Accounts)]
pub struct AddChapter<'info> {
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub comic: UncheckedAccount<'info>,
    #[account(mut, seeds = [b"chapter-list", comic.key().as_ref()], bump)]
    pub akoma_data: Account<'info, Akoma>,
    #[account(mut)]
    pub signer: Signer<'info>,
    pub system_program: Program<'info, System>,
}
#[derive(Accounts)]
pub struct EditDetail<'info> {
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub comic: UncheckedAccount<'info>,
    #[account(mut)]
    pub akoma_data: Account<'info, Akoma>,
    #[account(mut)]
    pub signer: Signer<'info>,
}
#[derive(Accounts)]
pub struct AddTreasury<'info> {
  /// CHECK: This is not dangerous because we don't read or write from this account
  pub comic: UncheckedAccount<'info>,
  #[account(mut)]
  pub akoma_data: Account<'info, Akoma>,
  #[account(mut)]
  pub signer: Signer<'info>,
}
#[derive(Accounts)]
pub struct BuyChapter<'info> {
    #[account(mut)]
    pub signer: Signer<'info>,
    pub akoma_data: Account<'info, Akoma>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub akoma_buyer_data: Account<'info, AkomaBuyer>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub treasury: AccountInfo<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub mint: UncheckedAccount<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub token_account: UncheckedAccount<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub comic: AccountInfo<'info>,
    /// CHECK: This is not dangerous because we don't read or write from this account
    pub token_metadata_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[account]
#[derive(InitSpace)]
pub struct Akoma {
    owner: Pubkey,
    collection: Pubkey,
    #[max_len(100)]
    comic_name: String,
    #[max_len(100)]
    comic_title: String,
    #[max_len(100)]
    chapters: Vec<Chapter>,
    treasury: Pubkey,
}

#[account]
#[derive(InitSpace)]
pub struct AkomaBuyer {
    owner: Pubkey,
    comic_pda: Pubkey,
    chapter_pda: Pubkey,
    #[max_len(100)]
    comic_name: String,
    #[max_len(120)]
    chapters: Vec<ChapterBought>
}
#[derive(AnchorDeserialize, AnchorSerialize, Clone, InitSpace)]
pub struct ChapterBought {
    #[max_len(3)]
    key: String,
    token_address: Pubkey
}
#[derive(AnchorDeserialize, AnchorSerialize, Clone, InitSpace)]
pub struct Chapter{
    #[max_len(3)]
    key: String,
    #[max_len(64)]
    uri: String,
    price: u64,
}

#[error_code]
pub enum Error {
    #[msg("Chapter ID cannot be empty")]
    ChapterValidation,
    #[msg("Chapter already exist")]
    ChapterAlreadyExist,
    #[msg("Chapter already bought")]
    ChapterAlreadyBought,
    #[msg("Chapter not found")]
    ChapterNotFound,
    #[msg("Invalid Comic PDA")]
    InvalidComicPDA,
    #[msg("Invalid Akoma PDA")]
    InvalidAkomaPDA,
    #[msg("Illegal Access")]
    Forbidden,
    #[msg("Invalid Treasury Account")]
    TreasuryAccountInvalid,
}
