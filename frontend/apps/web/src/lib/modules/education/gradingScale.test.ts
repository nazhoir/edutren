import { describe, expect, test } from "bun:test";
import {
	formatGradingScaleSummary,
	GRADING_SCALE_PRESETS,
	parseGradingScale,
	serializeGradingScale,
	validateGradingScale,
} from "./gradingScale";

describe("gradingScale", () => {
	test("semua templat cepat lolos validasi", () => {
		for (const preset of GRADING_SCALE_PRESETS) {
			expect(validateGradingScale(preset.ranges)).toBeNull();
			const serialized = serializeGradingScale(preset.ranges);
			expect(Array.isArray(serialized.ranges)).toBe(true);
			expect((serialized.ranges as unknown[]).length).toBe(preset.ranges.length);
		}
	});

	test("parsing objek kosong dan string JSON", () => {
		expect(parseGradingScale(null)).toEqual({ ranges: [], extras: {} });
		expect(parseGradingScale({})).toEqual({ ranges: [], extras: {} });
		expect(
			parseGradingScale(
				'{"ranges":[{"min":85,"max":100,"letter":"A","label":"Sangat baik"}],"passing_score":75}',
			),
		).toEqual({
			ranges: [{ min: "85", max: "100", letter: "A", label: "Sangat baik" }],
			extras: { passing_score: 75 },
		});
	});

	test("serialize mempertahankan kunci tambahan dan mengembalikan objek kosong saat tanpa rentang", () => {
		expect(serializeGradingScale([])).toEqual({});
		expect(
			serializeGradingScale(
				[{ min: "80", max: "100", letter: "A", label: "Baik sekali" }],
				{ passing_score: 75 },
			),
		).toEqual({
			passing_score: 75,
			ranges: [{ min: 80, max: 100, letter: "A", label: "Baik sekali" }],
		});
	});

	test("validasi menolak rentang terbalik, di luar 0-100, atau tanpa huruf", () => {
		expect(
			validateGradingScale([
				{ min: "90", max: "80", letter: "A", label: "Salah" },
			]),
		).toContain("tidak boleh lebih besar");
		expect(
			validateGradingScale([
				{ min: "-1", max: "50", letter: "D", label: "Salah" },
			]),
		).toContain("0 dan 100");
		expect(
			validateGradingScale([
				{ min: "80", max: "100", letter: "", label: "Baik" },
			]),
		).toContain("huruf nilai wajib diisi");
	});

	test("ringkasan tampilan terbaca untuk manusia", () => {
		expect(formatGradingScaleSummary({})).toBe("Belum diatur");
		expect(
			formatGradingScaleSummary({
				ranges: [
					{ min: 90, max: 100, letter: "A", label: "Sangat baik" },
					{ min: 80, max: 89, letter: "B", label: "Baik" },
				],
			}),
		).toBe("A (90-100), B (80-89)");
		expect(formatGradingScaleSummary({ passing_score: 75 })).toBe(
			"1 pengaturan khusus",
		);
	});
});
