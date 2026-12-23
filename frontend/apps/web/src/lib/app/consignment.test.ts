import { expect, test } from "bun:test";
import { type ConsignorDue, sortDues } from "./consignment";

const due = (id: string | null, total: number): ConsignorDue => ({
	supplier_id: id,
	supplier_name: id,
	total_minor: total,
	items: [
		{ product_id: `p-${id}`, product_name: "Kue", quantity: 1, amount_minor: total, entry_id: null },
	],
});

test("utang titipan dipilah: bisa dibayar, sudah lebih bayar, dan tanpa penitip", () => {
	const dues = sortDues([due(null, 800), due("ani", 4000), due("budi", -1600), due("cici", 500)]);
	expect(dues.payable.map((row) => row.supplier_id)).toEqual(["ani", "cici"]);
	expect(dues.ahead.map((row) => row.supplier_id)).toEqual(["budi"]);
	expect(dues.unowned.map((item) => item.amount_minor)).toEqual([800]);
	expect(dues.total).toBe(4500);
});
