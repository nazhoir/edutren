import { describe, expect, test } from "bun:test";
import {
	type BillWallet,
	type Payment,
	paymentBody,
	paymentProblem,
	walletRefusal,
} from "./billPayment";

const wallet: BillWallet = {
	wallet_id: "w",
	balance_minor: 30_000_00,
	status: "ACTIVE",
	has_pin: true,
	mandate_left_minor: null,
};
const payment = (over: Partial<Payment>): Payment => ({
	way: "CASH",
	total: 50_000_00,
	fromWallet: 0,
	rest: "CASH",
	reference: "",
	pin: "",
	...over,
});
const problem = (over: Partial<Payment>, own: Partial<BillWallet> = {}) =>
	paymentProblem(payment(over), 50_000_00, { ...wallet, ...own });

describe("membayar tagihan di loket", () => {
	test("dompet yang saldonya kurang ditolak, dan sisanya bisa tunai", () => {
		expect(problem({ way: "WALLET", pin: "123456" })).toBe(
			"Saldo dompet kurang Rp 20.000.",
		);
		const mixed = {
			way: "WALLET_AND",
			fromWallet: 30_000_00,
			pin: "123456",
		} as const;
		expect(problem(mixed)).toBeNull();
		expect(paymentBody(payment(mixed))).toEqual({
			channel: "CASH",
			amount_minor: 20_000_00,
			wallet_minor: 30_000_00,
			pin: "123456",
		});
	});

	test("PIN diminta, kecuali mandat wali masih mencukupi", () => {
		const part = { way: "WALLET", total: 30_000_00 } as const;
		expect(problem(part)).toBe("Isi PIN dompet.");
		expect(problem(part, { mandate_left_minor: 30_000_00 })).toBeNull();
		expect(
			problem(part, { has_pin: false, mandate_left_minor: 10_000_00 }),
		).toContain("Mandat wali bulan ini tinggal Rp 10.000");
	});

	test("nominal tidak melebihi sisa tagihan", () => {
		expect(problem({ total: 50_000_01 })).toContain("sisa tagihan");
		expect(problem({ total: 0 })).toBe("Isi nominal yang dibayar.");
		expect(problem({})).toBeNull();
	});

	test("dompet yang tidak bisa dipakai diberi sebabnya", () => {
		expect(walletRefusal(null)).toContain("belum punya dompet");
		expect(walletRefusal({ ...wallet, status: "FROZEN" })).toContain(
			"dibekukan",
		);
		expect(walletRefusal({ ...wallet, balance_minor: 0 })).toContain("kosong");
		expect(walletRefusal({ ...wallet, has_pin: false })).toContain("PIN");
		expect(walletRefusal(wallet)).toBeNull();
	});

	test("dompet yang menutup semuanya tidak memakai kanal kedua", () => {
		expect(
			paymentBody(
				payment({
					way: "WALLET_AND",
					total: 30_000_00,
					fromWallet: 30_000_00,
					reference: "TRF-1",
				}),
			),
		).toEqual({ channel: "WALLET", amount_minor: 30_000_00 });
	});
});
