import { describe, expect, test } from "bun:test";
import { awaitingCheck, countResult, drawer } from "./shopShift";

const shift = {
	id: "s",
	outlet_id: "o",
	cashier_user_id: "u",
	status: "OPEN",
	opened_at: "2026-12-23T00:00:00Z",
	opening_cash_minor: 10_000_000,
	sales_total_minor: 7_500_000,
	expected_cash_minor: 15_000_000,
};

describe("shift kasir", () => {
	test("uang di laci hanya kas awal dan penjualan tunai", () => {
		expect(drawer(shift)).toEqual({
			opening: 10_000_000,
			cash: 5_000_000,
			cashless: 2_500_000,
			expected: 15_000_000,
		});
	});

	test("selisih dijelaskan dengan arah dan jumlahnya", () => {
		expect(countResult(15_000_000, 15_000_000).matches).toBe(true);
		expect(countResult(14_500_000, 15_000_000)).toEqual({
			matches: false,
			text: expect.stringMatching(/kurang Rp.?5\.000 /),
		});
		expect(countResult(15_100_000, 15_000_000).text).toMatch(
			/lebih Rp.?1\.000 /,
		);
	});

	test("yang perlu diperiksa adalah shift yang sudah ditutup", () => {
		expect(
			awaitingCheck(
				["OPEN", "CLOSED", "DEPOSITED", "VERIFIED"].map((status) => ({
					status,
				})),
			),
		).toBe(2);
	});
});
