# Akoma Program

An Anchor program on Solana for publishing comics as on-chain collections and selling individual chapters as Metaplex NFTs.

A comic is represented by an on-chain `Akoma` account that stores its title, collection NFT, treasury, and a list of chapters (with URI and price). Readers create an `AkomaBuyer` account per comic and buy chapters; each purchase pays SOL to the treasury and mints a frozen, non-mutable Metaplex NFT for that chapter.

- **Program ID:** `47oHicyU5HsYDPuzhp447hLvupNgzuMmJZpHaWcgiwiA`
- **Framework:** Anchor `0.28.0`
- **Token metadata:** Metaplex Token Metadata (`metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s`)
- **Token standard:** SPL Token + Metaplex Metadata / Master Edition (1-of-N editions)

---

## How it works

```
Publisher                         Reader
   │                                │
   ├─ initialize ───────────────► Akoma PDA ("chapter-list" + comic)
   ├─ edit_detail                     │
   ├─ add_treasury_account            │
   ├─ add_chapter (id, uri, price)    │
   │                                  ├─ initialize_buyer ─► AkomaBuyer PDA
   │                                  │   ("chapter-bought-list" + comic + reader)
   │                                  │
   │                                  └─ buy_chapter(id)
   │                                        ├─ transfer SOL → treasury
   │                                        ├─ mint 1 SPL token → reader ATA
   │                                        ├─ freeze token account
   │                                        ├─ create metadata (collection, creator)
   │                                        ├─ create master edition (unlimited supply)
   │                                        └─ record purchase in AkomaBuyer
```

### Accounts / PDAs

| Account | Seeds | Purpose |
| --- | --- | --- |
| `Akoma` | `["chapter-list", comic.key()]` | Per-comic state: owner, collection mint, treasury, chapter catalog. |
| `AkomaBuyer` | `["chapter-bought-list", comic.key(), signer.key()]` | Per-reader, per-comic purchase history. |
| `comic` | External (e.g. `["atma", programId]`) | Identifier account used only as a seed source; unchecked by this program. |
| `metadata` | Metaplex PDA | Created by the Token Metadata program during purchase. |
| `master_edition` | Metaplex PDA | Created by the Token Metadata program during purchase. |

The `comic` account is an `UncheckedAccount`. It is never read or written; it only anchors the PDAs.

---

## Instructions

### `initialize(comic_id, comic_title, collection, treasury)`

Creates the `Akoma` PDA for a comic.

- Sets `comic_name = comic_id`, `comic_title`, `collection`, and `treasury`.
- Initializes an empty chapter list.
- **Note:** the `owner` is a hard-coded address (`87zq6EQpnvKVPxkLGLTRLhDhDJazepjTBBYtJnSZw7f4`), not the signer. The signer only pays rent.

### `edit_detail(comic_title, collection)`

Updates the comic title and collection mint. Only the stored `owner` may call it (`Forbidden` otherwise).

### `add_treasury_account(treasury)`

Replaces the treasury address. Only the stored `owner` may call it.

### `initialize_buyer(comic_id)`

Creates the reader's `AkomaBuyer` PDA for a comic.

- Stores `owner = signer`, `comic_pda`, `chapter_pda` (the comic's `Akoma` address), and `comic_name`.
- Initializes an empty purchase list.

### `add_chapter(chapter_id, uri, price)`

Adds a chapter to the comic's catalog. Only the stored `owner` may call it.

- Rejects an empty `chapter_id` (`ChapterValidation`).
- Rejects duplicate IDs (`ChapterAlreadyExist`).
- `price` is in lamports; `uri` is stored without a protocol prefix.

### `buy_chapter(chapter_id)`

Purchases a chapter and mints its NFT. Steps in order:

1. Validate the chapter ID is non-empty and exists (`ChapterValidation` / `ChapterNotFound`).
2. Ensure the `treasury` passed matches the comic's stored treasury (`TreasuryAccountInvalid`).
3. Ensure the signer is the owner of the passed `AkomaBuyer` (`Forbidden`).
4. Ensure the buyer account belongs to this comic and this comic's `Akoma` account
   (`InvalidComicPDA` / `InvalidAkomaPDA`).
5. Reject repeat purchases of the same chapter (`ChapterAlreadyBought`).
6. If `price > 0`, transfer `price` lamports from the signer to the treasury via a system transfer.
7. Mint exactly 1 SPL token to the reader's token account (signer is the mint authority).
8. Freeze the reader's token account (signer is the freeze authority).
9. Create Metaplex metadata:
   - name: `"<comic_title> : Ch. <chapter_id>"`,
   - symbol: `AKOMA`,
   - URI: `ipfs://<chapter_uri>`,
   - collection: the comic's collection mint (unverified),
   - creator: the comic owner (unverified, 100% share),
   - `is_mutable: false`.
10. Create a master edition with `max_supply: None`.
11. Append `{ key: chapter_id, token_address: token_account }` to the buyer's purchase list.

The caller must pre-create the mint (decimals `0`, signer as mint/freeze authority) and the associated token account before invoking `buy_chapter`; see the test for the exact setup.

---

## Data model

```rust
pub struct Akoma {
    owner: Pubkey,
    collection: Pubkey,
    comic_name: String,   // max 100
    comic_title: String,  // max 100
    chapters: Vec<Chapter>, // max 100
    treasury: Pubkey,
}

pub struct AkomaBuyer {
    owner: Pubkey,
    comic_pda: Pubkey,      // the comic seed account
    chapter_pda: Pubkey,    // the comic's Akoma account (name is historical)
    comic_name: String,     // max 100
    chapters: Vec<ChapterBought>, // max 120
}

pub struct Chapter {
    key: String,   // max 3 bytes
    uri: String,   // max 64 bytes
    price: u64,    // lamports
}

pub struct ChapterBought {
    key: String,          // max 3 bytes
    token_address: Pubkey, // reader ATA that holds the NFT
}
```

Account space is computed with `InitSpace` plus the 8-byte discriminator.

## Error codes

| Error | Message |
| --- | --- |
| `ChapterValidation` | Chapter ID cannot be empty |
| `ChapterAlreadyExist` | Chapter already exist |
| `ChapterAlreadyBought` | Chapter already bought |
| `ChapterNotFound` | Chapter not found |
| `InvalidComicPDA` | Invalid Comic PDA |
| `InvalidAkomaPDA` | Invalid Akoma PDA |
| `Forbidden` | Illegal Access |
| `TreasuryAccountInvalid` | Invalid Treasury Account |

---

## Project structure

```
.
├── Anchor.toml                     # Program IDs, provider, test config
├── Cargo.toml                      # Workspace
├── programs/
│   └── akoma-program/
│       ├── Cargo.toml              # Program dependencies
│       ├── Xargo.toml
│       └── src/lib.rs              # Program logic, accounts, errors
├── tests/
│   └── akoma-program.ts            # End-to-end Mocha tests
├── external_programs/
│   └── mpl_token_metadata.so       # Local Metaplex program used by tests
├── migrations/deploy.ts
└── package.json
```

## Prerequisites

- [Rust](https://rustup.rs/) + Solana toolchain (`cargo build-sbf`)
- [Anchor CLI](https://www.anchor-lang.com/docs/installation) `0.28.0`
- Node.js + Yarn
- A Solana wallet keypair

## Build

```bash
yarn install
anchor build
```

`anchor build` generates the IDL and TypeScript types under `target/`.

> **Wallet note:** `Anchor.toml` currently points to `/home/alan-linux/.config/solana/id.json`. Update `[provider].wallet` to your local keypair path (e.g. `~/.config/solana/id.json`) before running tests locally.

## Test

The tests run against a local validator and load the Metaplex Token Metadata program from `external_programs/mpl_token_metadata.so`.

```bash
anchor test
```

The test suite covers:

1. `initialize` — creating the comic.
2. `edit_detail` — creating a Metaplex collection and attaching it.
3. `add_treasury_account`.
4. `add_chapter` — chapter `"1"` with price `1000` lamports.
5. `initialize_buyer` + `buy_chapter` — creating the mint/ATA, paying the treasury, and minting the chapter NFT.

Useful scripts:

```bash
yarn lint      # prettier --check
yarn lint:fix  # prettier --write
```

## Deployment

```bash
anchor build
anchor deploy --provider.cluster devnet
```

Confirm the program ID in `declare_id!`, `Anchor.toml`, and the generated IDL match the deployed address.

---

## Security / implementation notes

These are observations from reading the current code, worth reviewing before production use:

- **Hard-coded owner.** `initialize` ignores the signer for ownership and assigns a fixed address. Every comic is controlled by the same key. Any signer can initialize a comic PDA, but only that owner can manage it. Consider passing and validating an owner instead.
- **Missing PDA constraints on management instructions.** `edit_detail`, `add_treasury_account`, and parts of `buy_chapter` accept an `Akoma` account without re-deriving its seeds from `comic`. Authorization relies solely on the stored `owner` comparison.
- **Ignored freeze result.** `token::freeze_account(freeze_ctx,);` discards the `Result`; a freeze failure will not abort the purchase. It should use `?`.
- **`max_supply: None`.** The master edition allows unlimited supply. Each `buy_chapter` mints exactly 1 token, but nothing prevents multiple NFTs for the same chapter outside this program. Use `Some(0)` (or a bounded supply) if chapters should be strictly one-of-one.
- **NFT metadata is immutable** (`is_mutable: false`) and the collection/creator are marked unverified at creation. Verification would require the collection authority to sign or a separate verification step.
- **Chapter limits are byte-based.** `key` is capped at 3 bytes and `uri` at 64 bytes; longer values will be truncated/rejected during deserialization depending on the `max_len` handling. Validate off-chain inputs accordingly.
- **`buy_chapter` does not validate the mint.** It assumes the provided mint is a fresh 0-decimal mint controlled by the signer and that the token account is the matching ATA. A production version should verify mint authority, decimals, freeze authority, and the mint/ATA relationship on-chain.
- **Treasury check is tautological in form** (`pay_sol_to` is read from the same account it is compared against), but it does ensure the passed `treasury` matches the stored value before transferring.
- **`chapter_pda` in `AkomaBuyer` actually stores the comic's `Akoma` PDA**, not a chapter PDA. Renaming would reduce confusion.
