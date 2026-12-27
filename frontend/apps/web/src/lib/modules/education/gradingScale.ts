// Helpers for structured `grading_scale_config` editing on `/modules/academic/curricula`.
// Stores a JSON object `{ ranges: [{ min, max, letter, label }] }` matching
// `docs/modules/academic.md` (FM-04) and `mod-academic`'s `is_object()` check.

export interface GradingScaleRange {
	min: string;
	max: string;
	letter: string;
	label: string;
}

export interface ParsedGradingScale {
	ranges: GradingScaleRange[];
	/** Any extra keys outside `ranges` are preserved on save so existing custom objects are not dropped. */
	extras: Record<string, unknown>;
}

export interface GradingScalePreset {
	key: string;
	label: string;
	ranges: GradingScaleRange[];
}

export const GRADING_SCALE_PRESETS: readonly GradingScalePreset[] = [
	{
		key: "school-ad",
		label: "Skala A-D (0-100)",
		ranges: [
			{ min: "90", max: "100", letter: "A", label: "Sangat baik" },
			{ min: "80", max: "89", letter: "B", label: "Baik" },
			{ min: "70", max: "79", letter: "C", label: "Cukup" },
			{ min: "0", max: "69", letter: "D", label: "Perlu bimbingan" },
		],
	},
	{
		key: "higher-ed-ae",
		label: "Skala A-E (Perguruan tinggi)",
		ranges: [
			{ min: "85", max: "100", letter: "A", label: "Sangat baik" },
			{ min: "75", max: "84", letter: "B", label: "Baik" },
			{ min: "65", max: "74", letter: "C", label: "Cukup" },
			{ min: "50", max: "64", letter: "D", label: "Kurang" },
			{ min: "0", max: "49", letter: "E", label: "Tidak lulus" },
		],
	},
];

export function emptyRange(): GradingScaleRange {
	return { min: "", max: "", letter: "", label: "" };
}

export function cloneRanges(
	ranges: readonly GradingScaleRange[],
): GradingScaleRange[] {
	return ranges.map((row) => ({ ...row }));
}

function asObject(raw: unknown): Record<string, unknown> {
	if (raw && typeof raw === "object" && !Array.isArray(raw)) {
		return raw as Record<string, unknown>;
	}
	if (typeof raw === "string" && raw.trim() !== "") {
		try {
			const parsed = JSON.parse(raw);
			if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
				return parsed as Record<string, unknown>;
			}
		} catch {
			return {};
		}
	}
	return {};
}

export function parseGradingScale(raw: unknown): ParsedGradingScale {
	const obj = asObject(raw);
	const extras: Record<string, unknown> = {};
	for (const [key, value] of Object.entries(obj)) {
		if (key !== "ranges") extras[key] = value;
	}
	const rawRanges = Array.isArray(obj.ranges) ? obj.ranges : [];
	const ranges: GradingScaleRange[] = rawRanges
		.filter(
			(item): item is Record<string, unknown> =>
				Boolean(item) && typeof item === "object" && !Array.isArray(item),
		)
		.map((item) => ({
			min: item.min === null || item.min === undefined ? "" : String(item.min),
			max: item.max === null || item.max === undefined ? "" : String(item.max),
			letter:
				item.letter === null || item.letter === undefined
					? ""
					: String(item.letter),
			label:
				item.label === null || item.label === undefined
					? ""
					: String(item.label),
		}));
	return { ranges, extras };
}

export function validateGradingScale(
	ranges: readonly GradingScaleRange[],
): string | null {
	for (let i = 0; i < ranges.length; i++) {
		const row = ranges[i];
		const rowNo = i + 1;
		const blank =
			row.min.trim() === "" &&
			row.max.trim() === "" &&
			row.letter.trim() === "" &&
			row.label.trim() === "";
		if (blank) continue;

		if (row.min.trim() === "" || row.max.trim() === "") {
			return `Baris ${rowNo}: nilai minimum dan maksimum wajib diisi.`;
		}
		const min = Number(row.min);
		const max = Number(row.max);
		if (!Number.isFinite(min) || !Number.isFinite(max)) {
			return `Baris ${rowNo}: nilai minimum dan maksimum harus berupa angka.`;
		}
		if (min < 0 || max > 100) {
			return `Baris ${rowNo}: rentang nilai harus berada di antara 0 dan 100.`;
		}
		if (min > max) {
			return `Baris ${rowNo}: nilai minimum tidak boleh lebih besar dari maksimum.`;
		}
		if (row.letter.trim() === "") {
			return `Baris ${rowNo}: huruf nilai wajib diisi.`;
		}
	}
	return null;
}

export function serializeGradingScale(
	ranges: readonly GradingScaleRange[],
	extras: Record<string, unknown> = {},
): Record<string, unknown> {
	const cleaned = ranges
		.filter(
			(row) =>
				row.min.trim() !== "" ||
				row.max.trim() !== "" ||
				row.letter.trim() !== "" ||
				row.label.trim() !== "",
		)
		.map((row) => ({
			min: Number(row.min),
			max: Number(row.max),
			letter: row.letter.trim(),
			label: row.label.trim(),
		}));
	if (cleaned.length === 0) return { ...extras };
	return { ...extras, ranges: cleaned };
}

export function formatGradingScaleSummary(raw: unknown): string {
	const parsed = parseGradingScale(raw);
	if (parsed.ranges.length > 0) {
		return parsed.ranges
			.map((row) => {
				const range =
					row.min !== "" && row.max !== "" ? `${row.min}-${row.max}` : "";
				const head = row.letter || row.label || "Rentang";
				return range ? `${head} (${range})` : head;
			})
			.join(", ");
	}
	const extraKeys = Object.keys(parsed.extras);
	if (extraKeys.length > 0) {
		return `${extraKeys.length} pengaturan khusus`;
	}
	return "Belum diatur";
}
