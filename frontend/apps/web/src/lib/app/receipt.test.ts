import { describe, expect, test } from "bun:test";
import { receiptLayout, receiptText, rollFrom, type SaleDetail } from "./receipt";

const sale: SaleDetail = {
	id: "s",
	sale_number: "POS/2026/12/00001",
	payment_method: "CASH",
	total_minor: 1_300_000,
	cash_received_minor: null,
	status: "COMPLETED",
	created_at: "2026-12-24T03:15:00Z",
	outlet_name: "Koperasi",
	outlet_location: null,
	cashier_name: "Bu Sari",
	voided_at: null,
	void_reason: null,
	items: [
		{ id: "1", item_name: "Buku tulis", quantity: 2, price_minor: 500_000 },
		{ id: "2", item_name: "Pensil", quantity: 1, price_minor: 300_000 },
	],
};

describe("struk", () => {
	test("tiap barang memuat jumlah, harga, dan hasil kalinya", () => {
		const text = receiptText(sale);
		expect(text.lines.map((line) => line.amount.replace(/\s/g, ""))).toEqual([
			"Rp10.000",
			"Rp3.000",
		]);
		expect(text.lines[0]?.count.replace(/\s/g, " ")).toStartWith("2 ×");
		expect(text.total.replace(/\s/g, "")).toBe("Rp13.000");
		expect(text.paidWith).toBe("Tunai");
		expect(text.facts.map((fact) => fact.value)).toContain("Bu Sari");
		expect(text.voided).toBeNull();
	});

	test("uang diterima dan kembalian tampil bila diisi kasir", () => {
		expect(receiptText(sale).cash).toBeNull();
		const { cash } = receiptText({ ...sale, cash_received_minor: 2_000_000 });
		expect(cash?.received.replace(/\s/g, "")).toBe("Rp20.000");
		expect(cash?.change.replace(/\s/g, "")).toBe("Rp7.000");
	});

	test("penjualan tanpa shift tidak menulis nama kasir", () => {
		const { facts } = receiptText({ ...sale, cashier_name: null });
		expect(facts.map((fact) => fact.label)).toEqual(["Nomor", "Waktu"]);
	});

	test("penjualan yang dibatalkan ditandai", () => {
		const text = receiptText({
			...sale,
			status: "VOIDED",
			voided_at: "2026-12-25T03:00:00Z",
		});
		expect(text.voided).toContain("Dibatalkan 25");
	});

	test("lebar kertas yang tidak dikenal kembali ke 58 mm", () => {
		expect([rollFrom("80"), rollFrom("58"), rollFrom("90"), rollFrom(null)]).toEqual(
			[80, 58, 58, 58],
		);
		expect(receiptLayout(80).widthMm).toBe(80);
	});
});
