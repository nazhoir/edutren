// The receipt of one bill payment: what it says, and the paper it is printed on.
import { PAPERS, type PrintProfile, resolveLayout } from "../../print/profile";
import type { ResolvedLayout } from "../../print/profile";
import { terbilang } from "../../print/terbilang";
import { dateId, dateTimeId, rupiah } from "../../shared/core/format";
import { enumLabel } from "../../shared/core/labels";
import { receiptLayout } from "./receipt";

export interface PaymentSummary {
	id: string;
	receipt_number: string;
	paid_at: string;
	amount_minor: number;
	channel: string;
	reference: string | null;
}

export interface PaymentReceipt extends PaymentSummary {
	/** 1 for the first payment of the bill, 2 for the second, and so on. */
	installment: number;
	invoice_number: string;
	invoice_title: string | null;
	due_on: string | null;
	total_minor: number;
	paid_before_minor: number;
	/** What was left to pay right after this payment. */
	remaining_minor: number;
	/** Given back later through credit notes, for the whole bill. */
	credited_minor: number;
	items: { label: string; amount_minor: number }[];
	payer_name: string;
	payer_number: string | null;
	issuer_name: string;
	received_by: string | null;
	parent_receipt_number: string | null;
	verify_url: string | null;
}

export const RECEIPT_PAPERS = [
	{ code: "A4", label: "A4" },
	{ code: "A5", label: "A5" },
	{ code: "58", label: "Struk 58 mm" },
	{ code: "80", label: "Struk 80 mm" },
] as const;
export type ReceiptPaper = (typeof RECEIPT_PAPERS)[number]["code"];

/** The stored choice, or else the paper of the print settings. */
export function paperFrom(
	stored: string | null,
	profile: PrintProfile,
): ReceiptPaper {
	const known = RECEIPT_PAPERS.find(({ code }) => code === stored);
	if (known) return known.code;
	return resolveLayout(profile, "receipts").paper === "A5" ? "A5" : "A4";
}

export const isRoll = (paper: ReceiptPaper): boolean =>
	paper === "58" || paper === "80";

export function layoutFor(
	paper: ReceiptPaper,
	profile: PrintProfile,
): ResolvedLayout {
	if (paper === "58") return receiptLayout(58);
	if (paper === "80") return receiptLayout(80);
	const base = resolveLayout(profile, "receipts");
	const sheet: ResolvedLayout = {
		...base,
		paper,
		orientation: "portrait",
		widthMm: PAPERS[paper].width,
		heightMm: PAPERS[paper].height,
		lineHeight: Math.min(base.lineHeight, 1.4),
	};
	if (paper === "A4") return sheet;
	const tight = (mm: number) => Math.min(mm, 10);
	return {
		...sheet,
		margin: {
			top: tight(base.margin.top),
			right: tight(base.margin.right),
			bottom: tight(base.margin.bottom),
			left: tight(base.margin.left),
		},
		fontSizePt: Math.min(base.fontSizePt, 9),
		letterhead: base.letterhead && {
			...base.letterhead,
			logo_size_mm: Math.min(base.letterhead.logo_size_mm ?? 22, 16),
		},
	};
}

export interface Fact {
	label: string;
	value: string;
}

export interface PaymentReceiptText {
	/** Who paid and for which bill. */
	payer: Fact[];
	/** When and how it was paid. */
	payment: Fact[];
	items: { label: string; amount: string }[];
	total: string;
	/** Empty for the first payment. */
	paidBefore: string | null;
	paid: string;
	remaining: string;
	words: string;
	/** Money that went back later, so the receipt is not read as the final state. */
	credited: string | null;
	settled: boolean;
}

const facts = (rows: [string, string | null | undefined][]): Fact[] =>
	rows.flatMap(([label, value]) => (value ? [{ label, value }] : []));

export function paymentReceiptText(
	receipt: PaymentReceipt,
): PaymentReceiptText {
	const settled = receipt.remaining_minor === 0;
	const first = receipt.installment === 1;
	return {
		payer: facts([
			["Diterima dari", receipt.payer_name],
			["Nomor induk", receipt.payer_number],
			["Untuk", receipt.invoice_title],
			["Nomor tagihan", receipt.invoice_number],
			["Bagian dari", receipt.parent_receipt_number],
		]),
		payment: facts([
			["Tanggal bayar", dateTimeId(receipt.paid_at)],
			["Metode", enumLabel(receipt.channel)],
			["Referensi", receipt.reference],
			[
				"Status",
				settled
					? first
						? "LUNAS"
						: `LUNAS (PEMBAYARAN KE-${receipt.installment})`
					: `CICILAN KE-${receipt.installment}`,
			],
			["Jatuh tempo", settled ? null : receipt.due_on && dateId(receipt.due_on)],
			["Diterima oleh", receipt.received_by],
		]),
		items: receipt.items.map((item) => ({
			label: item.label,
			amount: rupiah(item.amount_minor),
		})),
		total: rupiah(receipt.total_minor),
		paidBefore: receipt.paid_before_minor
			? rupiah(receipt.paid_before_minor)
			: null,
		paid: rupiah(receipt.amount_minor),
		remaining: rupiah(receipt.remaining_minor),
		words: terbilang(receipt.amount_minor),
		credited: receipt.credited_minor
			? `${rupiah(receipt.credited_minor)} dari tagihan ini sudah dikembalikan.`
			: null,
		settled,
	};
}
