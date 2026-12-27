// A shop receipt: what it says, and the roll of paper it is printed on.
import { FONTS, type ResolvedLayout } from "../../print/profile";
import { dateId, num, rupiah, timeId } from "../../shared/core/format";
import { enumLabel } from "../../shared/core/labels";

export interface SaleDetail {
	id: string;
	sale_number: string;
	payment_method: string;
	total_minor: number;
	/** Cash handed over; empty when it was the exact amount or not cash. */
	cash_received_minor: number | null;
	status: string;
	created_at: string;
	outlet_name: string | null;
	outlet_location: string | null;
	cashier_name: string | null;
	voided_at: string | null;
	void_reason: string | null;
	items: {
		id: string;
		item_name: string;
		quantity: number;
		price_minor: number;
	}[];
}

/** Widths of the paper rolls that receipt printers take. */
export const ROLLS = [58, 80] as const;
export type Roll = (typeof ROLLS)[number];

/** The stored choice, or the narrow roll that most small printers use. */
export const rollFrom = (stored: string | null): Roll =>
	ROLLS.find((width) => String(width) === stored) ?? 58;

/** Print heads leave a few millimeters on each side blank. */
export function receiptLayout(width: Roll): ResolvedLayout {
	const side = width === 58 ? 4 : 5;
	return {
		kind: "receipts",
		paper: "CUSTOM",
		orientation: "portrait",
		widthMm: width,
		heightMm: width,
		margin: { top: 3, right: side, bottom: 6, left: side },
		fontStack: FONTS.arial.stack,
		fontSizePt: width === 58 ? 8.5 : 10,
		lineHeight: 1.35,
		letterhead: null,
		place: "",
	};
}

export interface ReceiptText {
	facts: { label: string; value: string }[];
	lines: { name: string; count: string; amount: string }[];
	total: string;
	paidWith: string;
	/** Cash handed over and given back, when the cashier filled it in. */
	cash: { received: string; change: string } | null;
	/** Set once the sale was voided, so an old receipt is not taken for a valid one. */
	voided: string | null;
}

export function receiptText(sale: SaleDetail): ReceiptText {
	const facts = [
		{ label: "Nomor", value: sale.sale_number },
		{
			label: "Waktu",
			value: `${dateId(sale.created_at)}, ${timeId(sale.created_at)}`,
		},
	];
	if (sale.cashier_name)
		facts.push({ label: "Kasir", value: sale.cashier_name });
	return {
		facts,
		lines: sale.items.map((item) => ({
			name: item.item_name,
			count: `${num(item.quantity)} × ${rupiah(item.price_minor)}`,
			amount: rupiah(item.quantity * item.price_minor),
		})),
		total: rupiah(sale.total_minor),
		paidWith: enumLabel(sale.payment_method),
		cash:
			sale.cash_received_minor === null
				? null
				: {
						received: rupiah(sale.cash_received_minor),
						change: rupiah(sale.cash_received_minor - sale.total_minor),
					},
		voided:
			sale.status === "VOIDED"
				? `Dibatalkan ${dateId(sale.voided_at ?? sale.created_at)}`
				: null,
	};
}
