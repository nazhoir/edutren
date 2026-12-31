import { expect, test } from "bun:test";
import { sampleDataNotice } from "./sampleData";

const nothing = {
	modules_enabled: 9,
	number_formats: 0,
	persons: 0,
	employees: 0,
	students: 0,
	academic_periods: 0,
	guardians: 0,
	classes: 0,
	lessons: 0,
	invoices: 0,
	other_records: 0,
	skipped: [],
};

test("hanya menyebut yang benar-benar ditambahkan", () => {
	expect(sampleDataNotice({ ...nothing, students: 36, other_records: 1622 })).toBe(
		"Data contoh ditambahkan: 36 peserta didik, 1.622 data lain. 9 modul aktif.",
	);
});

test("menyebut bagian yang dilewati", () => {
	expect(sampleDataNotice({ ...nothing, skipped: ["presensi"] })).toBe(
		"Data contoh sudah lengkap, tidak ada yang ditambahkan. Dilewati karena sudah ada data Anda di sana: presensi.",
	);
});
