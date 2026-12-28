import { describe, expect, test } from "bun:test";
import { everyPage } from "./pages";

/** A list of `total` numbers served in pages of `size`. */
const server = (total: number, size: number) => {
	const calls: (string | undefined)[] = [];
	const load = async (cursor?: string) => {
		calls.push(cursor);
		const from = cursor ? Number(cursor) : 0;
		const items = Array.from(
			{ length: Math.min(size, total - from) },
			(_, i) => from + i,
		);
		return {
			items,
			next: from + size < total ? String(from + size) : null,
		};
	};
	return { load, calls };
};

describe("membaca daftar sampai habis", () => {
	test("mengikuti kursor sampai halaman terakhir", async () => {
		const { load, calls } = server(250, 100);
		const { items, next } = await everyPage(load, 1000);
		expect(items).toHaveLength(250);
		expect(next).toBeNull();
		expect(calls).toEqual([undefined, "100", "200"]);
	});

	test("berhenti pada batas dan memberi tahu kelanjutannya", async () => {
		const { load } = server(500, 100);
		const first = await everyPage(load, 200);
		expect(first.items).toHaveLength(200);
		expect(first.next).toBe("200");
		const rest = await everyPage(load, 1000, first.next);
		expect(rest.items[0]).toBe(200);
		expect(rest.items).toHaveLength(300);
	});

	test("kursor yang tidak maju tidak berputar tanpa akhir", async () => {
		const { items } = await everyPage(
			async () => ({ items: [1], next: "sama" }),
			1000,
		);
		expect(items).toHaveLength(2);
	});
});
