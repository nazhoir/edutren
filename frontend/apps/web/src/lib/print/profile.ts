// Print profile: letterhead (kop), paper, margins, and font shared by every printed
// administrative document. Stored by the backend under the `print_profile` setting
// (see backend/crates/edutren-core/src/print_profile.rs, which validates the same shape).

export const PAPERS = {
	A4: { label: "A4 (210 × 297 mm)", width: 210, height: 297 },
	F4: { label: "F4 / Folio (215 × 330 mm)", width: 215, height: 330 },
	LETTER: { label: "Letter (216 × 279 mm)", width: 215.9, height: 279.4 },
	LEGAL: { label: "Legal (216 × 356 mm)", width: 215.9, height: 355.6 },
	A5: { label: "A5 (148 × 210 mm)", width: 148, height: 210 },
	CR80: { label: "CR80 · Kartu identitas (85,6 × 54 mm)", width: 53.98, height: 85.6 },
	CUSTOM: { label: "Kustom (mm)", width: 210, height: 297 },
} as const;
export type PaperCode = keyof typeof PAPERS;

/**
 * Font keys mirror `print_profile::FONTS`. Each stack starts with the font most offices
 * have installed and falls back to a bundled, metric-compatible open font so a page
 * looks the same on a server without Microsoft fonts.
 */
export const FONTS = {
	times_new_roman: {
		label: "Times New Roman",
		stack: '"Times New Roman", Tinos, "Liberation Serif", serif',
	},
	arial: {
		label: "Arial",
		stack: 'Arial, Arimo, "Liberation Sans", Helvetica, sans-serif',
	},
	bookman_old_style: {
		label: "Bookman Old Style",
		stack: '"Bookman Old Style", "URW Bookman", Bookman, Caladea, Georgia, serif',
	},
	cambria: {
		label: "Cambria",
		stack: "Cambria, Caladea, Georgia, serif",
	},
	plus_jakarta_sans: {
		label: "Plus Jakarta Sans",
		stack: '"Plus Jakarta Sans Variable", "Plus Jakarta Sans", sans-serif',
	},
	sora: { label: "Sora", stack: '"Sora Variable", Sora, sans-serif' },
} as const;
export type FontKey = keyof typeof FONTS;

export const DOCUMENT_KINDS = {
	letters: "Surat",
	report_cards: "Rapor",
	id_cards: "Kartu identitas",
	certificates: "Sertifikat & piagam",
	receipts: "Kuitansi & bukti bayar",
	general: "Cetakan lain",
} as const;
export type DocumentKind = keyof typeof DOCUMENT_KINDS;

export const LINE_SIZES = {
	sm: { label: "Kecil", pt: 10 },
	md: { label: "Sedang", pt: 12 },
	lg: { label: "Besar", pt: 14 },
	xl: { label: "Sangat besar", pt: 18 },
} as const;
export type LineSize = keyof typeof LINE_SIZES;

export const RULES = {
	double: "Garis ganda",
	thick_thin: "Tebal-tipis",
	single: "Garis tunggal",
	none: "Tanpa garis",
} as const;
export type RuleStyle = keyof typeof RULES;

export interface Margins {
	top: number;
	right: number;
	bottom: number;
	left: number;
}

export interface LetterheadLine {
	text: string;
	size?: LineSize;
	bold?: boolean;
}

export interface Letterhead {
	enabled: boolean;
	mode?: "manual" | "image";
	header_image?: string | null;
	header_height_mm?: number;
	header_width_mm?: number;
	logo?: string | null;
	logo_right?: string | null;
	logo_size_mm?: number;
	logo_align?: "left" | "center" | "right";
	logo_offset_x_mm?: number;
	logo_offset_y_mm?: number;
	lines: LetterheadLine[];
	align?: "center" | "left" | "right";
	text_color?: string;
	line_height?: number;
	rule?: RuleStyle;
	rule_thickness_mm?: number;
	rule_color?: string;
}

/** A per-document override; any field left out follows the base profile. */
export interface LayoutOverride {
	paper?: PaperCode;
	custom_width_mm?: number;
	custom_height_mm?: number;
	orientation?: "portrait" | "landscape";
	margin_mm?: Margins;
	font_family?: FontKey;
	font_size_pt?: number;
	line_height?: number;
	letterhead_enabled?: boolean;
}

export interface PrintProfile {
	paper: PaperCode;
	custom_width_mm?: number;
	custom_height_mm?: number;
	orientation: "portrait" | "landscape";
	margin_mm: Margins;
	font_family: FontKey;
	font_size_pt: number;
	line_height: number;
	letterhead: Letterhead;
	/** City printed before the date next to signatures, e.g. "Jombang". */
	place?: string | null;
	overrides?: Partial<Record<DocumentKind, LayoutOverride>>;
}

/** Fully resolved layout for one document kind. */
export interface ResolvedLayout {
	kind: DocumentKind;
	paper: PaperCode;
	orientation: "portrait" | "landscape";
	widthMm: number;
	heightMm: number;
	margin: Margins;
	fontStack: string;
	fontSizePt: number;
	lineHeight: number;
	letterhead: Letterhead | null;
	place: string;
}

export const MAX_LOGO_BYTES = 256 * 1024;
export const MAX_HEADER_IMAGE_BYTES = 512 * 1024;
export const MAX_LINES = 6;
export const MAX_LINE_CHARS = 160;

/** Shown in the letterhead form as an example; never printed. */
const SAMPLE_LINES = ["Alamat lembaga, kota, kode pos", "Telepon · email · situs web"];

/** The profile as it goes on paper: letterhead lines nobody filled in are left out. */
export const printable = (profile: PrintProfile): PrintProfile => ({
	...profile,
	letterhead: {
		...profile.letterhead,
		lines: profile.letterhead.lines.filter((line) => !SAMPLE_LINES.includes(line.text.trim())),
	},
});

export function defaultProfile(institutionName = ""): PrintProfile {
	return {
		paper: "A4",
		orientation: "portrait",
		margin_mm: { top: 20, right: 20, bottom: 20, left: 25 },
		font_family: "times_new_roman",
		font_size_pt: 12,
		line_height: 1.5,
		letterhead: {
			enabled: true,
			logo: null,
			logo_right: null,
			lines: institutionName
				? [
						{ text: institutionName.toUpperCase(), size: "lg", bold: true },
						...SAMPLE_LINES.map((text) => ({ text, size: "sm" as const })),
					]
				: [],
			align: "center",
			rule: "double",
		},
		place: "",
		overrides: {},
	};
}

const isObject = (value: unknown): value is Record<string, unknown> =>
	typeof value === "object" && value !== null && !Array.isArray(value);

/**
 * Reads a stored value; anything unknown or malformed falls back to the default so a
 * print never fails because of an old or partial setting.
 */
export function normalizeProfile(
	value: unknown,
	institutionName = "",
): PrintProfile {
	const base = defaultProfile(institutionName);
	if (!isObject(value)) return base;
	const out: PrintProfile = { ...base, overrides: {} };
	if (typeof value.paper === "string" && value.paper in PAPERS)
		out.paper = value.paper as PaperCode;
	if (inRange(value.custom_width_mm, 40, 600))
		out.custom_width_mm = value.custom_width_mm as number;
	if (inRange(value.custom_height_mm, 40, 600))
		out.custom_height_mm = value.custom_height_mm as number;
	if (value.orientation === "landscape" || value.orientation === "portrait")
		out.orientation = value.orientation;
	const margins = readMargins(value.margin_mm);
	if (margins) out.margin_mm = margins;
	if (typeof value.font_family === "string" && value.font_family in FONTS)
		out.font_family = value.font_family as FontKey;
	if (inRange(value.font_size_pt, 8, 16))
		out.font_size_pt = value.font_size_pt as number;
	if (inRange(value.line_height, 1, 2.5))
		out.line_height = value.line_height as number;
	if (typeof value.place === "string") out.place = value.place;
	if (isObject(value.letterhead)) {
		const lh = value.letterhead;
		const HEX = /^#[0-9a-fA-F]{6}$/;
		out.letterhead = {
			enabled: lh.enabled !== false,
			mode:
				lh.mode === "image" || lh.mode === "IMAGE" ? "image" : "manual",
			header_image: typeof lh.header_image === "string" ? lh.header_image : null,
			header_height_mm: inRange(lh.header_height_mm, 10, 100)
				? (lh.header_height_mm as number)
				: undefined,
			header_width_mm: inRange(lh.header_width_mm, 50, 300)
				? (lh.header_width_mm as number)
				: undefined,
			logo: typeof lh.logo === "string" ? lh.logo : null,
			logo_right: typeof lh.logo_right === "string" ? lh.logo_right : null,
			logo_size_mm: inRange(lh.logo_size_mm, 8, 60)
				? (lh.logo_size_mm as number)
				: undefined,
			logo_align:
				lh.logo_align === "center" || lh.logo_align === "right"
					? lh.logo_align
					: "left",
			logo_offset_x_mm: inRange(lh.logo_offset_x_mm, -50, 50)
				? (lh.logo_offset_x_mm as number)
				: undefined,
			logo_offset_y_mm: inRange(lh.logo_offset_y_mm, -30, 30)
				? (lh.logo_offset_y_mm as number)
				: undefined,
			lines: Array.isArray(lh.lines)
				? lh.lines
						.filter(isObject)
						.filter((line) => typeof line.text === "string")
						.slice(0, MAX_LINES)
						.map((line) => ({
							text: String(line.text),
							size:
								typeof line.size === "string" && line.size in LINE_SIZES
									? (line.size as LineSize)
									: "md",
							bold: line.bold === true,
						}))
				: [],
			align:
				lh.align === "left" || lh.align === "right" ? lh.align : "center",
			text_color:
				typeof lh.text_color === "string" && HEX.test(lh.text_color)
					? lh.text_color
					: undefined,
			line_height: inRange(lh.line_height, 1, 2.2)
				? (lh.line_height as number)
				: undefined,
			rule:
				typeof lh.rule === "string" && lh.rule in RULES
					? (lh.rule as RuleStyle)
					: "double",
			rule_thickness_mm: inRange(lh.rule_thickness_mm, 0.2, 4)
				? (lh.rule_thickness_mm as number)
				: undefined,
			rule_color:
				typeof lh.rule_color === "string" && HEX.test(lh.rule_color)
					? lh.rule_color
					: undefined,
		};
	}
	if (isObject(value.overrides)) {
		for (const [kind, raw] of Object.entries(value.overrides)) {
			if (!(kind in DOCUMENT_KINDS) || !isObject(raw)) continue;
			const override: LayoutOverride = {};
			if (typeof raw.paper === "string" && raw.paper in PAPERS)
				override.paper = raw.paper as PaperCode;
			if (raw.orientation === "landscape" || raw.orientation === "portrait")
				override.orientation = raw.orientation;
			const m = readMargins(raw.margin_mm);
			if (m) override.margin_mm = m;
			if (typeof raw.font_family === "string" && raw.font_family in FONTS)
				override.font_family = raw.font_family as FontKey;
			if (inRange(raw.font_size_pt, 6, 16))
				override.font_size_pt = raw.font_size_pt as number;
			if (inRange(raw.line_height, 1, 2.5))
				override.line_height = raw.line_height as number;
			if (typeof raw.letterhead_enabled === "boolean")
				override.letterhead_enabled = raw.letterhead_enabled;
			(out.overrides as Record<string, LayoutOverride>)[kind] = override;
		}
	}
	return out;
}

function inRange(value: unknown, min: number, max: number): boolean {
	return typeof value === "number" && value >= min && value <= max;
}

function readMargins(value: unknown): Margins | null {
	if (!isObject(value)) return null;
	const keys = ["top", "right", "bottom", "left"] as const;
	if (!keys.every((key) => inRange(value[key], 0, 50))) return null;
	return {
		top: value.top as number,
		right: value.right as number,
		bottom: value.bottom as number,
		left: value.left as number,
	};
}

/** Base profile merged with the override of one document kind. */
export function resolveLayout(
	profile: PrintProfile,
	kind: DocumentKind,
): ResolvedLayout {
	const override = profile.overrides?.[kind] ?? {};
	const isCard = kind === "id_cards";
	const paper = override.paper ?? (isCard ? "CR80" : profile.paper);
	const orientation =
		override.orientation ?? (isCard ? "landscape" : profile.orientation);
	const baseSize =
		paper === "CUSTOM"
			? {
					width: override.custom_width_mm ?? profile.custom_width_mm ?? 210,
					height: override.custom_height_mm ?? profile.custom_height_mm ?? 297,
				}
			: PAPERS[paper];
	const landscape = orientation === "landscape";
	const defaultMargin: Margins = isCard
		? { top: 3, right: 3, bottom: 3, left: 3 }
		: profile.margin_mm;
	const letterheadOn =
		(override.letterhead_enabled ?? (isCard ? false : profile.letterhead.enabled)) &&
		(profile.letterhead.lines.length > 0 ||
			Boolean(profile.letterhead.logo) ||
			Boolean(profile.letterhead.logo_right) ||
			Boolean(profile.letterhead.header_image));
	const w = landscape ? Math.max(baseSize.width, baseSize.height) : Math.min(baseSize.width, baseSize.height);
	const h = landscape ? Math.min(baseSize.width, baseSize.height) : Math.max(baseSize.width, baseSize.height);
	return {
		kind,
		paper,
		orientation,
		widthMm: paper === "CUSTOM" ? (landscape && baseSize.width < baseSize.height ? baseSize.height : baseSize.width) : w,
		heightMm: paper === "CUSTOM" ? (landscape && baseSize.width < baseSize.height ? baseSize.width : baseSize.height) : h,
		margin: override.margin_mm ?? defaultMargin,
		fontStack: FONTS[override.font_family ?? profile.font_family].stack,
		fontSizePt: override.font_size_pt ?? (isCard ? 8 : profile.font_size_pt),
		lineHeight: override.line_height ?? (isCard ? 1.2 : profile.line_height),
		letterhead: letterheadOn ? profile.letterhead : null,
		place: profile.place?.trim() ?? "",
	};
}

/** `@page` rule for the browser print dialog. */
export function pageRule(layout: ResolvedLayout): string {
	const m = layout.margin;
	return `@page { size: ${layout.widthMm}mm ${layout.heightMm}mm; margin: ${m.top}mm ${m.right}mm ${m.bottom}mm ${m.left}mm; }`;
}

/** Problems that the backend would refuse, in Indonesian, or `null` when valid. */
export function profileProblem(profile: PrintProfile): string | null {
	const margins = [profile.margin_mm, ...Object.values(profile.overrides ?? {}).map((o) => o.margin_mm)];
	for (const m of margins) {
		if (!m) continue;
		for (const v of [m.top, m.right, m.bottom, m.left]) {
			if (!(v >= 0 && v <= 50)) return "Margin cetak harus 0 sampai 50 mm.";
		}
	}
	const sizes = [
		{ value: profile.font_size_pt, min: 8 },
		...Object.entries(profile.overrides ?? {}).map(([k, o]) => ({
			value: o.font_size_pt,
			min: k === "id_cards" ? 6 : 8,
		})),
	];
	if (sizes.some((s) => s.value !== undefined && !(s.value >= s.min && s.value <= 16)))
		return "Ukuran huruf harus 6–16 pt untuk kartu identitas atau 8–16 pt untuk dokumen lain.";
	const heights = [profile.line_height, ...Object.values(profile.overrides ?? {}).map((o) => o.line_height)];
	if (heights.some((v) => v !== undefined && !(v >= 1 && v <= 2.5)))
		return "Jarak baris harus 1 sampai 2,5.";
	if (profile.letterhead.lines.length > MAX_LINES)
		return `Kop surat maksimal ${MAX_LINES} baris.`;
	if (profile.letterhead.lines.some((l) => Array.from(l.text).length > MAX_LINE_CHARS))
		return `Satu baris kop maksimal ${MAX_LINE_CHARS} karakter.`;
	if ((profile.place ?? "").length > 80) return "Nama tempat maksimal 80 karakter.";
	return null;
}

/** Value to store: drops empty lines and overrides that change nothing. */
export function profileForSave(profile: PrintProfile): PrintProfile {
	const overrides: Partial<Record<DocumentKind, LayoutOverride>> = {};
	for (const [kind, override] of Object.entries(profile.overrides ?? {})) {
		const clean = Object.fromEntries(
			Object.entries(override).filter(([, v]) => v !== undefined && v !== null),
		) as LayoutOverride;
		if (Object.keys(clean).length) overrides[kind as DocumentKind] = clean;
	}
	return {
		...profile,
		place: profile.place?.trim() || null,
		letterhead: {
			...profile.letterhead,
			logo: profile.letterhead.logo || null,
			logo_right: profile.letterhead.logo_right || null,
			lines: profile.letterhead.lines
				.map((l) => ({ ...l, text: l.text.trim() }))
				.filter((l) => l.text.length > 0),
		},
		overrides,
	};
}

/** Indonesian long date, e.g. "21 Desember 2026". */
export function longDate(value: string | Date | null | undefined): string {
	if (!value) return "";
	const date = typeof value === "string" ? new Date(`${value.slice(0, 10)}T00:00:00`) : value;
	if (Number.isNaN(date.getTime())) return "";
	return new Intl.DateTimeFormat("id-ID", {
		day: "numeric",
		month: "long",
		year: "numeric",
	}).format(date);
}

/** Checks a logo or header image file before it is read into a data URL. */
export function logoProblem(
	file: { type: string; size: number },
	maxBytes: number = MAX_LOGO_BYTES,
): string | null {
	if (!["image/png", "image/jpeg", "image/webp", "image/svg+xml"].includes(file.type))
		return "Gambar harus berupa PNG, JPG, WebP, atau SVG.";
	if (file.size > maxBytes)
		return `Ukuran gambar maksimal ${Math.round(maxBytes / 1024)} KB.`;
	return null;
}
