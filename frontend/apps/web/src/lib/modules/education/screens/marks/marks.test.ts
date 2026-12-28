import { describe, expect, test } from "bun:test";
import { ATTENDANCE, LEVELS } from "./choices";
import { changesOf, entriesOf, fillEmpty, filled, type Sheet } from "./marks";

const sheet: Sheet = {
	title: "VII-A",
	students: [
		{
			student_id: "a",
			full_name: "Ahmad",
			nis: "1",
			mark: "BSH",
			note: "Rapi",
		},
		{
			student_id: "b",
			full_name: "Budi",
			nis: null,
			mark: null,
			note: null,
		},
	],
};

describe("lembar isian sekelas", () => {
	test("lembar yang belum disentuh tidak mengirim apa pun", () => {
		const entries = entriesOf(sheet);
		expect(changesOf(sheet, entries)).toEqual([]);
		expect(filled(entries)).toBe(1);
	});

	test("hanya siswa yang berubah yang dikirim", () => {
		const entries = entriesOf(sheet);
		entries.b = { mark: "MB", note: "  Perlu latihan " };
		expect(changesOf(sheet, entries)).toEqual([
			{ student_id: "b", mark: "MB", note: "Perlu latihan" },
		]);
	});

	test("mengosongkan nilai ikut menghapus catatannya", () => {
		const entries = entriesOf(sheet);
		entries.a = { mark: null, note: "Rapi" };
		expect(changesOf(sheet, entries)).toEqual([
			{ student_id: "a", mark: null, note: null },
		]);
	});

	test("isi yang kosong tidak menimpa nilai yang sudah ada", () => {
		const entries = fillEmpty(entriesOf(sheet), "SB");
		expect(entries.a?.mark).toBe("BSH");
		expect(entries.b?.mark).toBe("SB");
		expect(filled(entries)).toBe(2);
	});

	test("setiap pilihan punya nama Indonesia, bukan kodenya", () => {
		for (const { value, label } of [...LEVELS, ...ATTENDANCE])
			expect(label).not.toBe(value);
	});
});
