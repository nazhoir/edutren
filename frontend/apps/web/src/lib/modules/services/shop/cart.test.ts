import { expect, test } from "bun:test";
import { cartLines, fitCart, type Product, setQty } from "./cart";

const product = (id: string, stock: number, price_minor = 10_000): Product => ({
	id,
	name: id,
	description: null,
	price_minor,
	stock,
	in_stock: stock > 0,
});

test("jumlah tidak melewati stok dan nol mengeluarkan barang", () => {
	const seragam = product("seragam", 3);
	expect(setQty({}, seragam, 5)).toEqual({ seragam: 3 });
	expect(setQty({ seragam: 2 }, seragam, 0)).toEqual({});
	expect(setQty({}, seragam, Number.NaN)).toEqual({});
});

test("jumlah harga mengikuti isi keranjang", () => {
	const products = [product("seragam", 3, 85_000), product("topi", 9, 20_000)];
	expect(cartLines({ seragam: 2, topi: 1 }, products).total).toBe(190_000);
});

test("keranjang mengikuti stok terbaru", () => {
	expect(fitCart({ seragam: 3, hilang: 1 }, [product("seragam", 1)])).toEqual({ seragam: 1 });
});
