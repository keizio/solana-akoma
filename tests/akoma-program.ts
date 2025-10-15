import * as anchor from '@coral-xyz/anchor'
import { Program } from '@coral-xyz/anchor'
import { AkomaProgram } from '../target/types/akoma_program'
import { expect } from 'chai'
import { PublicKey } from '@solana/web3.js'
import {
	getAssociatedTokenAddress,
	TOKEN_PROGRAM_ID,
	createInitializeMintInstruction,
	MINT_SIZE,
	createAssociatedTokenAccountInstruction,
} from '@solana/spl-token' // IGNORE THESE ERRORS IF ANY
import { Metaplex, walletAdapterIdentity } from '@metaplex-foundation/js'

describe('akoma-program', () => {
	const provider = anchor.AnchorProvider.env()
	anchor.setProvider(provider)

	const akomaProgram = anchor.workspace.AkomaProgram as Program<AkomaProgram>
	const TOKEN_METADATA_PROGRAM_ID = new PublicKey(
		'metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s'
	)

	const [atmaComic, _] = PublicKey.findProgramAddressSync(
		[anchor.utils.bytes.utf8.encode('atma'), akomaProgram.programId.toBuffer()],
		akomaProgram.programId
	)

	const [akomaData, bump] = PublicKey.findProgramAddressSync(
		[anchor.utils.bytes.utf8.encode('chapter-list'), atmaComic.toBuffer()],
		akomaProgram.programId
	)

	const TREASURY = new PublicKey('87zq6EQpnvKVPxkLGLTRLhDhDJazepjTBBYtJnSZw7f4')

	it('Initialize', async () => {
		const tx = await akomaProgram.methods
			.initialize(
				'atma',
				'To Edit',
				anchor.web3.SystemProgram.programId,
				TREASURY
			)
			.accounts({
				signer: provider.wallet.publicKey,
				akomaData: akomaData,
				comic: atmaComic,
			})
			.rpc()

		expect(tx).to.be.ok
	})

	it('Edit Detail', async () => {
		const METAPLEX = Metaplex.make(provider.connection).use(
			walletAdapterIdentity(provider.wallet)
		)

		const collection = await METAPLEX.nfts().create({
			symbol: 'AKOMA',
			name: 'Atma collection',
			uri: '',
			sellerFeeBasisPoints: 0,
			isCollection: true,
		})
		const tx = await akomaProgram.methods
			.editDetail('Atma', collection.mintAddress)
			.accounts({
				signer: provider.wallet.publicKey,
				akomaData: akomaData,
				comic: atmaComic,
			})
			.rpc()

		expect(tx).to.be.ok
	})

	it('Add Treasury', async () => {
		const tx = await akomaProgram.methods
			.addTreasuryAccount(TREASURY)
			.accounts({
				signer: provider.wallet.publicKey,
				akomaData: akomaData,
				comic: atmaComic,
			})
			.rpc()

		expect(tx).to.be.ok
	})

	it('Add Chapter', async () => {
		const addTx = await akomaProgram.methods
			.addChapter('1', '', new anchor.BN(1000))
			.accounts({
				comic: atmaComic,
				signer: provider.wallet.publicKey,
				akomaData: akomaData,
				systemProgram: anchor.web3.SystemProgram.programId,
			})
			.rpc()

		expect(addTx).to.be.ok
	})

	it('Buy Chapter', async () => {
		const [akomaBuyerData, bump] = PublicKey.findProgramAddressSync(
			[
				anchor.utils.bytes.utf8.encode('chapter-bought-list'),
				atmaComic.toBuffer(),
				provider.wallet.publicKey.toBuffer(),
			],
			akomaProgram.programId
		)

		const tx = await akomaProgram.methods
			.initializeBuyer('atma')
			.accounts({
				signer: provider.wallet.publicKey,
				akomaBuyerData: akomaBuyerData,
				akomaData: akomaData,
				comic: atmaComic,
			})
			.rpc()

		expect(tx).to.be.ok

		const lamports: number =
			await akomaProgram.provider.connection.getMinimumBalanceForRentExemption(
				MINT_SIZE
			)
		const getMetadata = async (
			mint: anchor.web3.PublicKey
		): Promise<anchor.web3.PublicKey> => {
			return PublicKey.findProgramAddressSync(
				[
					Buffer.from('metadata'),
					TOKEN_METADATA_PROGRAM_ID.toBuffer(),
					mint.toBuffer(),
				],
				TOKEN_METADATA_PROGRAM_ID
			)[0]
		}

		const getMasterEdition = async (
			mint: anchor.web3.PublicKey
		): Promise<anchor.web3.PublicKey> => {
			return anchor.web3.PublicKey.findProgramAddressSync(
				[
					Buffer.from('metadata'),
					TOKEN_METADATA_PROGRAM_ID.toBuffer(),
					mint.toBuffer(),
					Buffer.from('edition'),
				],
				TOKEN_METADATA_PROGRAM_ID
			)[0]
		}

		const mintKey: anchor.web3.Keypair = anchor.web3.Keypair.generate()

		const NftTokenAccount = await getAssociatedTokenAddress(
			mintKey.publicKey,
			provider.wallet.publicKey
		)

		const mint_tx = new anchor.web3.Transaction().add(
			anchor.web3.SystemProgram.createAccount({
				fromPubkey: provider.wallet.publicKey,
				newAccountPubkey: mintKey.publicKey,
				space: MINT_SIZE,
				programId: TOKEN_PROGRAM_ID,
				lamports,
			}),
			createInitializeMintInstruction(
				mintKey.publicKey,
				0,
				provider.wallet.publicKey,
				provider.wallet.publicKey
			),
			createAssociatedTokenAccountInstruction(
				provider.wallet.publicKey,
				NftTokenAccount,
				provider.wallet.publicKey,
				mintKey.publicKey
			)
		)

		await akomaProgram.provider.sendAndConfirm(mint_tx, [mintKey])

		const metadataAddress = await getMetadata(mintKey.publicKey)
		const masterEdition = await getMasterEdition(mintKey.publicKey)

		const checkData = await akomaProgram.account.akoma.fetch(akomaData)
		const buyTx = await akomaProgram.methods
			.buyChapter('1')
			.accounts({
				akomaBuyerData: akomaBuyerData,
				signer: provider.wallet.publicKey,
				akomaData: akomaData,
				treasury: checkData.treasury,
				mint: mintKey.publicKey,
				tokenAccount: NftTokenAccount,
				masterEdition: masterEdition,
				metadata: metadataAddress,
				systemProgram: anchor.web3.SystemProgram.programId,
				tokenProgram: TOKEN_PROGRAM_ID,
				tokenMetadataProgram: TOKEN_METADATA_PROGRAM_ID,
				comic: atmaComic,
			})
			.rpc()

		expect(buyTx).to.be.ok
	})
})
