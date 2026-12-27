import { describe, expect, test } from "bun:test";
import { defaultProfile } from "../../print/profile";
import {
	layoutFor,
	type PaymentReceipt,
	paperFrom,
	paymentReceiptText,
} from "./invoiceReceipt";

const receipt: PaymentReceipt = {
	id: "0190f5c2-0000-7000-8000-000000000001",
	receipt_number: "KW/2026/12/00002",
	paid_at: "2026-12-24T03:00:00Z",
	amount_minor: 10_000_000,
	channel: "CASH",
	reference: null,
	installment: 2,
	invoice_number: "INV/2026/12/00001",
	invoice_title: "SPP Desember 2026",
	due_on: "2026-12-31",
	total_minor: 25_000_000,
	paid_before_minor: 5_000_000,
	remaining_minor: 10_000_000,
	credited_minor: 0,
	items: [{ label: "SPP", amount_minor: 25_000_000 }],
	payer_name: "Ahmad Fauzi",
	payer_number: "1234",
	issuer_name: "SMA Uji",
	received_by: "Bendahara",
	parent_receipt_number: null,
	verify_url: null,
};
const value = (rows: { label: string; value: string }[], label: string) =>
	rows.find((row) => row.label === label)?.value;

describe("kuitansi tagihan", () => {
	test("cicilan menyebut urutan, sisa, dan terbilang", () => {
		const text = paymentReceiptText(receipt);
		expect(value(text.payment, "Status")).toBe("CICILAN KE-2");
		expect(value(text.payment, "Jatuh tempo")).toContain("2026");
		expect(text.paidBefore).toBe("Rp 50.000");
		expect(text.remaining).toBe("Rp 100.000");
		expect(text.words).toBe("Seratus ribu rupiah");
	});

	test("pembayaran penuh tertulis lunas tanpa jatuh tempo", () => {
		const text = paymentReceiptText({
			...receipt,
			installment: 1,
			amount_minor: 25_000_000,
			paid_before_minor: 0,
			remaining_minor: 0,
		});
		expect(value(text.payment, "Status")).toBe("LUNAS");
		expect(value(text.payment, "Jatuh tempo")).toBeUndefined();
		expect(text.paidBefore).toBeNull();
	});

	test("uang yang dikembalikan disebut", () => {
		expect(
			paymentReceiptText({ ...receipt, credited_minor: 1_000_000 }).credited,
		).toBe("Rp 10.000 dari tagihan ini sudah dikembalikan.");
	});

	test("kertas mengikuti pilihan perangkat, lalu pengaturan cetak", () => {
		const profile = defaultProfile("SMA Uji");
		expect(paperFrom("80", profile)).toBe("80");
		expect(paperFrom("F4", profile)).toBe("A4");
		profile.overrides = { receipts: { paper: "A5" } };
		expect(paperFrom(null, profile)).toBe("A5");
		expect(layoutFor("A5", profile)).toMatchObject({
			widthMm: 148,
			heightMm: 210,
			margin: { top: 10, right: 10, bottom: 10, left: 10 },
		});
		expect(layoutFor("58", profile).letterhead).toBeNull();
	});
});
