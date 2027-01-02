// Paying one bill at the counter: from the pupil's wallet, another way, or both. The screen checks
// what the server checks again, so the cashier knows before the money changes hands.
import { rupiah } from "../../shared/core/format";

/** `GET /api/v1/invoicing/{id}/wallet` */
export interface BillWallet {
	wallet_id: string;
	balance_minor: number;
	status: string;
	has_pin: boolean;
	/** What the guardian's mandate still allows this month; empty without an active mandate. */
	mandate_left_minor: number | null;
}

export type Channel = "CASH" | "TRANSFER" | "VA" | "QRIS";
/** `WALLET_AND` takes part from the wallet and the rest through another channel. */
export type Way = Channel | "WALLET" | "WALLET_AND";

export const CHANNEL_LABEL: Record<Channel, string> = {
	CASH: "Tunai",
	TRANSFER: "Transfer bank",
	VA: "Virtual account",
	QRIS: "QRIS",
};

export interface Payment {
	way: Way;
	/** Everything paid now. */
	total: number;
	/** Taken from the wallet, for `WALLET_AND`. */
	fromWallet: number;
	/** How the rest is paid, for `WALLET_AND`. */
	rest: Channel;
	reference: string;
	pin: string;
	/** The school's account a transfer came in on, and its proof. */
	account: string;
	proof: string | null;
}

/** How the part outside the wallet is paid; nothing when the wallet pays it all. */
export const restChannel = ({ way, rest }: Payment): Channel | null =>
	way === "WALLET_AND" ? rest : way === "WALLET" ? null : way;

export const usesWallet = (way: Way) =>
	way === "WALLET" || way === "WALLET_AND";

/** The part the wallet pays. */
export const walletPart = ({ way, total, fromWallet }: Payment): number =>
	way === "WALLET" ? total : way === "WALLET_AND" ? fromWallet : 0;

/** Why this wallet cannot pay at all. */
export function walletRefusal(wallet: BillWallet | null): string | null {
	if (!wallet) return "Peserta didik ini belum punya dompet.";
	if (wallet.status !== "ACTIVE") return "Dompetnya sedang dibekukan.";
	if (wallet.balance_minor <= 0) return "Saldo dompetnya kosong.";
	if (!wallet.has_pin && wallet.mandate_left_minor === null)
		return "Dompetnya belum punya PIN atau mandat wali. Setel PIN di Dompet & Tabungan dulu.";
	return null;
}

/** The mandate of a guardian stands in for the PIN as far as it goes. */
export const mandateCovers = (wallet: BillWallet, part: number): boolean =>
	wallet.mandate_left_minor !== null && part <= wallet.mandate_left_minor;

/** What still keeps the payment from being recorded, in the order of the form. */
export function paymentProblem(
	payment: Payment,
	due: number,
	wallet: BillWallet | null,
): string | null {
	const { way, total, fromWallet, pin } = payment;
	if (total <= 0) return "Isi nominal yang dibayar.";
	if (total > due)
		return `Nominal melebihi sisa tagihan ${rupiah(due)}.`;
	const part = walletPart(payment);
	const unproven =
		restChannel(payment) === "TRANSFER" && total > part && !payment.proof
			? "Unggah bukti transfernya."
			: null;
	if (!usesWallet(way)) return unproven;
	const refusal = walletRefusal(wallet);
	if (refusal || !wallet) return refusal;
	if (part <= 0) return "Isi nominal yang diambil dari dompet.";
	if (way === "WALLET_AND" && fromWallet > total)
		return "Bagian dari dompet melebihi nominal yang dibayar.";
	if (part > wallet.balance_minor)
		return `Saldo dompet kurang ${rupiah(part - wallet.balance_minor)}.`;
	if (mandateCovers(wallet, part) || pin.trim()) return unproven;
	return wallet.has_pin
		? "Isi PIN dompet."
		: `Mandat wali bulan ini tinggal ${rupiah(wallet.mandate_left_minor ?? 0)}. Kurangi bagian dari dompet, atau setel PIN dompet.`;
}

/** The request body; a wallet that covers everything needs no second channel. */
export function paymentBody(payment: Payment): Record<string, unknown> {
	const part = walletPart(payment);
	const rest = payment.total - part;
	const pin = payment.pin.trim();
	const own = {
		...(part > 0 && pin ? { pin } : {}),
		...(rest > 0 && payment.reference.trim()
			? { reference: payment.reference.trim() }
			: {}),
		...(rest > 0 && restChannel(payment) === "TRANSFER"
			? {
					proof_file_key: payment.proof,
					...(payment.account ? { account_id: payment.account } : {}),
				}
			: {}),
	};
	if (part > 0 && rest === 0)
		return { channel: "WALLET", amount_minor: part, ...own };
	return {
		channel: restChannel(payment),
		amount_minor: rest,
		...(part > 0 ? { wallet_minor: part } : {}),
		...own,
	};
}

/** `GET /api/v1/portal/invoicing/{id}/wallet` */
export interface ChildWallet {
	balance_minor: number;
	status: string;
}

/** Why a guardian cannot pay from this wallet at all. */
export function guardianRefusal(
	wallet: ChildWallet | null,
	child: string,
): string | null {
	if (!wallet)
		return `${child} belum punya dompet. Minta petugas keuangan membukanya.`;
	if (wallet.status !== "ACTIVE")
		return `Dompet ${child} sedang dibekukan. Hubungi petugas keuangan.`;
	if (wallet.balance_minor <= 0)
		return `Saldo dompet ${child} kosong. Isi dulu lewat petugas keuangan.`;
	return null;
}

/** What still keeps a guardian from paying this amount. */
export function guardianProblem(
	amount: number,
	due: number,
	wallet: ChildWallet | null,
	child: string,
): string | null {
	const refusal = guardianRefusal(wallet, child);
	if (refusal || !wallet) return refusal;
	if (amount <= 0) return "Isi nominal yang dibayar.";
	if (amount > due) return `Melebihi sisa tagihan ${rupiah(due)}.`;
	if (amount > wallet.balance_minor)
		return `Saldo dompet kurang ${rupiah(amount - wallet.balance_minor)}.`;
	return null;
}
