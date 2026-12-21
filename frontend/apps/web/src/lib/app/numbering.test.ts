// Numbering: subjects, validation, and parity of the client preview render with the backend.
// The vector cases are made from `render_pattern_at` in
// `backend/crates/edutren-shared/src/numbering.rs` (tests `renders_all_tokens` etc.).
import { describe, expect, test } from "bun:test";

import {
	formatLabel,
	NUMBER_SUBJECTS,
	patternProblem,
	renderNumberPattern,
	subjectProblem,
} from "./numbering";

describe("render token penomoran", () => {
	const now = new Date(Date.UTC(2026, 2, 5)); // Maret = III

	test("sama dengan backend untuk token lengkap", () => {
		expect(
			renderNumberPattern(
				"{SEQ:3}/{KLASIFIKASI}/SMAAH/{BULAN_ROMAWI}/{TAHUN}/{BULAN}/{YY}",
				7,
				4,
				now,
			),
		).toBe("007/PP.03/SMAAH/III/2026/03/26");
	});

	test("varian {SEQ} dan {SEQn}", () => {
		expect(renderNumberPattern("A-{SEQ5}-{SEQ}-{SEQ:2}", 12, 4, now)).toBe(
			"A-00012-0012-12",
		);
		expect(renderNumberPattern("INV/{TAHUN}/{BULAN}/{SEQ:5}", 42, 4, now)).toBe(
			"INV/2026/03/00042",
		);
	});
});

describe("validasi format", () => {
	test("pola harus memuat urutan", () => {
		expect(patternProblem("")).toContain("wajib diisi");
		expect(patternProblem("INV/{TAHUN}")).toContain("SEQ");
		expect(patternProblem("INV/{TAHUN}/{SEQ:5}")).toBeNull();
		expect(patternProblem("A-{SEQ5}")).toBeNull();
	});

	test("subjek dan jenis dokumen", () => {
		expect(subjectProblem("TIDAK_ADA", "")).toContain("tidak dikenali");
		expect(subjectProblem("LETTER", "undangan resmi")).toContain("tanpa spasi");
		expect(subjectProblem("LETTER", "UNDANGAN")).toBeNull();
		expect(subjectProblem("LETTER", "")).toBeNull();
		expect(NUMBER_SUBJECTS.map((item) => item.code)).toContain("INVOICE");
		expect(NUMBER_SUBJECTS.map((item) => item.code)).toContain("JOURNAL");
		expect(NUMBER_SUBJECTS.map((item) => item.code)).toContain("POS_SALE");
	});

	test("label format per jenis", () => {
		expect(formatLabel({ subject: "LETTER", kind: null }, () => "Surat")).toBe(
			"Surat",
		);
		expect(
			formatLabel({ subject: "LETTER", kind: "UNDANGAN" }, () => "Surat"),
		).toBe("Surat · UNDANGAN");
	});
});
