import { describe, expect, test } from "bun:test";
import {
	defaultDesign,
	defaultQrConfig,
	isBlankSigner,
	newSignerBlock,
	parseRecipients,
	tidyDesign,
	tidyQr,
	tidySigner,
} from "./LetterStudioTypes";

describe("letter studio fields", () => {
	test("a recipient's degree stays part of the name", () => {
		expect(
			parseRecipients("Siti Aminah, S.Pd.; Wali Kelas; Jl. Merdeka 1; Bogor\n\nBudi\tKepala TU\n;tanpa nama"),
		).toEqual([
			{ name: "Siti Aminah, S.Pd.", role: "Wali Kelas", address: "Jl. Merdeka 1; Bogor" },
			{ name: "Budi", role: "Kepala TU", address: null },
		]);
	});

	test("numbers return to their limits and an emptied field to its default", () => {
		const design = tidyDesign({
			...defaultDesign(),
			font_size_pt: 90,
			line_height: undefined as unknown as number,
			margin_mm: { top: -5, right: 20, bottom: 99, left: null as unknown as number },
		});
		expect(design.font_size_pt).toBe(16);
		expect(design.line_height).toBe(1.45);
		expect(design.margin_mm).toEqual({ top: 0, right: 20, bottom: 50, left: 25 });
		const qr = tidyQr({ ...defaultQrConfig(), size_mm: 5, x_mm: 400, y_mm: 10 }, 165, 257);
		expect([qr.size_mm, qr.x_mm, qr.y_mm]).toEqual([14, 151, 10]);
		expect(tidySigner({ ...newSignerBlock(), stamp_size_mm: 500 }).stamp_size_mm).toBe(50);
	});

	test("only an untouched signer is replaced by a stored profile", () => {
		expect(isBlankSigner(newSignerBlock())).toBe(true);
		expect(isBlankSigner({ ...newSignerBlock(), full_name: "Budi" })).toBe(false);
		expect(isBlankSigner({ ...newSignerBlock(), user_id: "u1" })).toBe(false);
	});
});
