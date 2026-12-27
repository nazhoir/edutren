import { expect, describe as group, test } from "bun:test";
import {
	cleanParts,
	describe,
	editableText,
	fromPairs,
	objectText,
	pairsProblem,
	toPairs,
	withText,
} from "./structured";

const parts = [{ name: "tujuan", label: "Tujuan pembelajaran" }];

group("membaca data terstruktur", () => {
	test("objek tampil sebagai label dan isi, bukan JSON", () => {
		expect(describe({ tujuan: "Memahami", kosong: "" }, parts)).toEqual([
			{ label: "Tujuan pembelajaran", text: "Memahami" },
		]);
		expect(objectText({ correct: ["A", "C"] })).toBe("Jawaban benar: A, C");
		expect(objectText({ correct: { 1: "B" } })).toBe("Jawaban benar: 1: B");
		expect(objectText({})).toBe("–");
	});
	test("bagian bernama urut seperti di formulir, sisanya di belakang", () => {
		const form = [
			{ name: "capaian", label: "Capaian" },
			{ name: "bahasa", label: "Bahasa" },
		];
		const stored = { lain: "x", bahasa: "Arab", capaian: "PAI" };
		expect(describe(stored, form).map((line) => line.text)).toEqual([
			"PAI",
			"Arab",
			"x",
		]);
	});
	test("uang, tanggal, ya/tidak, dan status dibaca apa adanya", () => {
		const text = objectText({
			amount_minor: 150000,
			lunas: true,
			mulai: "2026-07-01",
			status: "APPROVED",
		});
		expect(text).toContain("Rp");
		expect(text).toContain("Lunas: Ya");
		expect(text).toContain("1 Juli 2026");
		expect(text).toContain("Disetujui");
	});
	test("daftar objek diberi nomor", () => {
		expect(describe([{ baris: 1 }, { baris: 2 }]).map((l) => l.label)).toEqual([
			"1",
			"2",
		]);
	});
});

group("isian bernama tetap", () => {
	test("kunci lain dan bentuk daftar tetap ada", () => {
		const before = { tujuan: "a", langkah: ["x", "y"], sistem: { v: 1 } };
		expect(withText(before, "langkah", "x\nz\n")).toEqual({
			tujuan: "a",
			langkah: ["x", "z", ""],
			sistem: { v: 1 },
		});
		expect(withText(before, "tujuan", "")).toEqual({
			langkah: ["x", "y"],
			sistem: { v: 1 },
		});
		expect(editableText(before.sistem)).toBeNull();
	});
	test("yang kosong tidak ikut disimpan", () => {
		expect(
			cleanParts({ a: " x ", b: " ", c: ["x", ""], d: [""], e: 0 }),
		).toEqual({
			a: "x",
			c: ["x"],
			e: 0,
		});
		expect(cleanParts("")).toEqual({});
	});
});

group("isian nama dan nilai", () => {
	test("bolak-balik tanpa kehilangan data", () => {
		const stored = {
			Sosial: 80,
			Catatan: "Baik",
			rinci: { a: 1 },
			kode: "007",
		};
		expect(fromPairs(toPairs(stored))).toEqual(stored);
	});
	test("baris tanpa nama dan nama ganda ditolak", () => {
		expect(pairsProblem([{ label: "", value: "80" }])).toBe(
			"Baris 1 belum diberi nama.",
		);
		expect(
			pairsProblem([
				{ label: "Sosial", value: "80" },
				{ label: "sosial ", value: "70" },
			]),
		).toBe('"Sosial" tertulis dua kali.');
		expect(pairsProblem([{ label: "", value: "" }])).toBeNull();
	});
});
