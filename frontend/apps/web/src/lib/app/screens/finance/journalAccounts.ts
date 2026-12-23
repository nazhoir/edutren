// The accounts behind the automatic journals. The keys follow `MAPPING_KEYS` of `mod-accounting`.
export interface Account {
	id: string;
	code: string;
	name: string;
	category: string;
}

export interface Mapping {
	mapping_key: string;
	account_id: string;
}

export interface JournalAccount {
	key: string;
	label: string;
	/** What ends up in this account. */
	use: string;
	/** Kind of account that fits. */
	category: string;
}

export const JOURNAL_ACCOUNTS: JournalAccount[] = [
	{
		key: "CASH",
		label: "Kas dan bank",
		use: "Uang yang diterima dan dibayarkan.",
		category: "ASSET",
	},
	{
		key: "REVENUE",
		label: "Pendapatan",
		use: "Tagihan yang dibayar dan penjualan toko.",
		category: "REVENUE",
	},
	{
		key: "INVENTORY",
		label: "Persediaan barang toko",
		use: "Barang yang sudah diterima dari pemasok dan belum terjual.",
		category: "ASSET",
	},
	{
		key: "COGS",
		label: "Harga pokok penjualan",
		use: "Harga beli dari barang yang terjual.",
		category: "EXPENSE",
	},
	{
		key: "ACCOUNTS_PAYABLE",
		label: "Utang ke pemasok",
		use: "Pembelian yang belum dibayar dan barang titipan yang sudah terjual.",
		category: "LIABILITY",
	},
	{
		key: "WALLET_LIABILITY",
		label: "Titipan saldo dompet",
		use: "Saldo dompet siswa dan pegawai yang belum dipakai.",
		category: "LIABILITY",
	},
	{
		key: "EXPENSE",
		label: "Beban operasional",
		use: "Klaim biaya yang disetujui serta barang toko yang rusak atau hilang.",
		category: "EXPENSE",
	},
	{
		key: "SALARY_EXPENSE",
		label: "Beban gaji",
		use: "Gaji pada penggajian yang diposting.",
		category: "EXPENSE",
	},
	{
		key: "SALARY_PAYABLE",
		label: "Utang gaji",
		use: "Gaji bersih yang harus dibayarkan ke pegawai.",
		category: "LIABILITY",
	},
	{
		key: "TAX_PAYABLE",
		label: "Utang pajak",
		use: "PPh 21 yang dipotong dari gaji.",
		category: "LIABILITY",
	},
];

export const missingAccounts = (stored: Record<string, string>) =>
	JOURNAL_ACCOUNTS.filter(({ key }) => !stored[key]);

export const changedKeys = (
	stored: Record<string, string>,
	picked: Record<string, string>,
) =>
	JOURNAL_ACCOUNTS.map(({ key }) => key).filter(
		(key) => picked[key] && picked[key] !== stored[key],
	);

/** Accounts of the fitting kind, plus the one in use when it is of another kind. */
export const accountChoices = (
	accounts: Account[],
	item: JournalAccount,
	current: string | undefined,
) =>
	accounts.filter(
		(account) => account.category === item.category || account.id === current,
	);
