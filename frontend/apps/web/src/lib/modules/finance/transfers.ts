// Paying by bank transfer: the accounts of the school, and the proof a payer sends with it.
import type { PayToAccount } from "@edutren/api-client";
import { dateId, rupiah } from "../../shared/core/format";

export const PROOF_ACCEPT = "image/jpeg,image/png,image/webp,application/pdf";

export interface Transfer {
	account: string;
	amount: number;
	paidOn: string;
	sender: string;
	proof: string | null;
	note: string;
}

/** What still keeps the transfer from being reported, in the order of the form. */
export function transferProblem(
	transfer: Transfer,
	due: number,
	today: string,
): string | null {
	if (!transfer.account) return "Pilih rekening tujuan transfernya.";
	if (transfer.amount <= 0) return "Isi nominal yang ditransfer.";
	if (transfer.amount > due)
		return `Nominal melebihi yang harus dibayar, ${rupiah(due)}.`;
	if (!transfer.paidOn) return "Isi tanggal transfer.";
	if (transfer.paidOn > today)
		return `Tanggal transfer tidak boleh setelah ${dateId(today)}.`;
	if (!transfer.sender.trim()) return "Isi nama pemilik rekening pengirim.";
	if (!transfer.proof) return "Unggah bukti transfernya.";
	return null;
}

export const transferBody = (transfer: Transfer) => ({
	account_id: transfer.account,
	amount_minor: transfer.amount,
	paid_on: transfer.paidOn,
	sender_name: transfer.sender.trim(),
	proof_file_key: transfer.proof,
	...(transfer.note.trim() ? { note: transfer.note.trim() } : {}),
});

/** In groups of four, the way it is read aloud and checked. */
export const spacedNumber = (number: string): string =>
	number.replace(/(.{4})(?=.)/g, "$1 ");

export const accountLabel = (account: PayToAccount): string =>
	`${account.bank_name} ${account.account_number} a.n. ${account.account_holder}`;
