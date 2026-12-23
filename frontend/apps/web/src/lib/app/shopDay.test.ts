import { describe, expect, test } from "bun:test";
import { type Product, runningLow, type Sale, soldToday } from "./shopDay";

const now = new Date(2026, 11, 23, 14, 30);
const sale = (hour: number, day: number, total: number, status = "COMPLETED") =>
	({
		id: `${day}-${hour}`,
		sale_number: "S",
		payment_method: "CASH",
		total_minor: total,
		status,
		created_at: new Date(2026, 11, day, hour).toISOString(),
	}) satisfies Sale;
const product = (name: string, stock: number, over: Partial<Product> = {}) =>
	({
		id: name,
		name,
		unit: "PCS",
		stock_qty: stock,
		min_stock: 5,
		track_stock: true,
		status: "ACTIVE",
		...over,
	}) satisfies Product;

describe("beranda toko", () => {
	test("penjualan hari ini tanpa yang dibatalkan dan tanpa kemarin", () => {
		expect(
			soldToday(
				[
					sale(0, 23, 1000),
					sale(9, 23, 2500),
					sale(10, 23, 9000, "VOIDED"),
					sale(23, 22, 700),
				],
				now,
			),
		).toEqual({ count: 2, total: 3500 });
	});

	test("stok menipis: hanya barang aktif yang dihitung, paling kosong dulu", () => {
		expect(
			runningLow([
				product("Buku", 5),
				product("Pensil", 0),
				product("Nasi", 0, { track_stock: false }),
				product("Lama", 0, { status: "INACTIVE" }),
				product("Tas", 6),
			]).map(({ name }) => name),
		).toEqual(["Pensil", "Buku"]);
	});
});
