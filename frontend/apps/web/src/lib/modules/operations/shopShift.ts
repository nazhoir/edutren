// A cashier shift as the shop screens show it: whose drawer, and how much should be in it.
import { rupiah } from "../../shared/core/format";

export interface Shift {
	id: string;
	outlet_id: string;
	cashier_user_id: string;
	status: string;
	opened_at: string;
	opening_cash_minor: number;
	/** Every sale of the shift, whatever it was paid with. */
	sales_total_minor: number;
	/** Opening cash plus the cash sales. */
	expected_cash_minor: number;
}

/** The money of a shift, split into what lies in the drawer and what does not. */
export function drawer(shift: Shift): {
	opening: number;
	cash: number;
	cashless: number;
	expected: number;
} {
	const cash = shift.expected_cash_minor - shift.opening_cash_minor;
	return {
		opening: shift.opening_cash_minor,
		cash,
		cashless: shift.sales_total_minor - cash,
		expected: shift.expected_cash_minor,
	};
}

/** How the counted money compares with what should be there. */
export function countResult(
	counted: number,
	expected: number,
): { matches: boolean; text: string } {
	const difference = counted - expected;
	if (difference === 0)
		return { matches: true, text: "Uang di laci cocok dengan catatan." };
	return {
		matches: false,
		text: `Uang di laci ${difference < 0 ? "kurang" : "lebih"} ${rupiah(Math.abs(difference))} dari catatan.`,
	};
}

/** Closed shifts nobody has checked yet. */
export const awaitingCheck = (shifts: readonly { status: string }[]): number =>
	shifts.filter(({ status }) => status === "CLOSED" || status === "DEPOSITED")
		.length;
