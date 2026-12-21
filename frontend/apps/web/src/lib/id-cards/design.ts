// Card design model shared by the card designer, the single-card preview, and the
// print sheet. A design side is stored as `front_json` / `back_json` on
// `mod_id_card_templates`; positions and sizes are in millimetres.
import qrcode from "qrcode-generator";

export const CARD_SIZES = {
	CR80: { label: "CR80 · kartu ATM (85,6 × 54 mm)", width: 85.6, height: 54 },
	A7: { label: "A7 (74 × 105 mm)", width: 74, height: 105 },
	CUSTOM: { label: "Kustom (mengikuti CR80)", width: 85.6, height: 54 },
} as const;
export type CardSizeCode = keyof typeof CARD_SIZES;

export const CARD_FIELDS = {
	holder_name: { label: "Nama pemegang", sample: "Ahmad Fauzan" },
	number: { label: "NIS / NIP", sample: "2026.07.0123" },
	role: { label: "Status (siswa/pegawai)", sample: "Siswa" },
	unit: { label: "Kelas / jabatan", sample: "VII A" },
	card_uid: { label: "UID kartu", sample: "0193F2A7C1" },
	valid_until: { label: "Berlaku sampai", sample: "30 Juni 2029" },
	institution: { label: "Nama lembaga", sample: "MTs Contoh" },
} as const;
export type CardField = keyof typeof CARD_FIELDS;

export type ElementType = "text" | "field" | "qr" | "logo" | "photo" | "rect";

export const ELEMENT_LABELS: Record<ElementType, string> = {
	text: "Teks tetap",
	field: "Data pemegang",
	qr: "Kode QR",
	logo: "Logo lembaga",
	photo: "Kotak foto",
	rect: "Bidang warna",
};

export interface CardElement {
	id: string;
	type: ElementType;
	x: number;
	y: number;
	w: number;
	h: number;
	text?: string;
	field?: CardField;
	size_pt?: number;
	bold?: boolean;
	color?: string;
	align?: "left" | "center" | "right";
	fill?: string;
	radius?: number;
}

export interface CardSide {
	background?: string;
	elements: CardElement[];
	/** Only read on the front: the card's orientation. */
	orientation?: "landscape" | "portrait";
}

export interface CardData {
	holder_name: string;
	number?: string | null;
	role?: string | null;
	unit?: string | null;
	card_uid?: string | null;
	valid_until?: string | null;
	qr_payload?: string | null;
}

const ROLE_LABELS: Record<string, string> = {
	STUDENT: "Siswa",
	EMPLOYEE: "Pegawai",
	OTHER: "Anggota",
};

export function roleLabel(role: string | null | undefined): string {
	return role ? (ROLE_LABELS[role] ?? role) : "";
}

let counter = 0;
export function newElementId(): string {
	counter += 1;
	return `el${Date.now().toString(36)}${counter}`;
}

export function cardSize(code: string | null | undefined, orientation: "landscape" | "portrait" = "landscape") {
	const size = CARD_SIZES[(code ?? "CR80") as CardSizeCode] ?? CARD_SIZES.CR80;
	const long = Math.max(size.width, size.height);
	const short = Math.min(size.width, size.height);
	return orientation === "portrait" ? { width: short, height: long } : { width: long, height: short };
}

const HEX = /^#[0-9a-fA-F]{6}$/;
const clamp = (value: unknown, min: number, max: number, fallback: number) =>
	typeof value === "number" && Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : fallback;

/** Reads a stored side; unknown values are dropped so a broken design still renders. */
export function normalizeSide(value: unknown, fallback: CardSide): CardSide {
	if (typeof value !== "object" || value === null || Array.isArray(value)) return fallback;
	const raw = value as Record<string, unknown>;
	if (!Array.isArray(raw.elements)) return fallback;
	const elements: CardElement[] = [];
	for (const item of raw.elements.slice(0, 80)) {
		if (typeof item !== "object" || item === null) continue;
		const e = item as Record<string, unknown>;
		if (typeof e.type !== "string" || !(e.type in ELEMENT_LABELS)) continue;
		elements.push({
			id: typeof e.id === "string" ? e.id : newElementId(),
			type: e.type as ElementType,
			x: clamp(e.x, -5, 110, 0),
			y: clamp(e.y, -5, 110, 0),
			w: clamp(e.w, 1, 110, 20),
			h: clamp(e.h, 1, 110, 6),
			text: typeof e.text === "string" ? e.text.slice(0, 200) : undefined,
			field: typeof e.field === "string" && e.field in CARD_FIELDS ? (e.field as CardField) : undefined,
			size_pt: clamp(e.size_pt, 4, 28, 8),
			bold: e.bold === true,
			color: typeof e.color === "string" && HEX.test(e.color) ? e.color : undefined,
			align: e.align === "center" || e.align === "right" ? e.align : "left",
			fill: typeof e.fill === "string" && HEX.test(e.fill) ? e.fill : undefined,
			radius: clamp(e.radius, 0, 20, 0),
		});
	}
	return {
		background: typeof raw.background === "string" && HEX.test(raw.background) ? raw.background : "#ffffff",
		elements,
		orientation: raw.orientation === "portrait" ? "portrait" : "landscape",
	};
}

/** Starter design: green band with logo and institution, photo, holder data, QR. */
export function defaultFront(): CardSide {
	return {
		background: "#ffffff",
		orientation: "landscape",
		elements: [
			{ id: "band", type: "rect", x: 0, y: 0, w: 85.6, h: 13, fill: "#0b6b4e" },
			{ id: "accent", type: "rect", x: 0, y: 13, w: 85.6, h: 1, fill: "#c9a227" },
			{ id: "logo", type: "logo", x: 3, y: 2, w: 9, h: 9 },
			{ id: "inst", type: "field", field: "institution", x: 14, y: 2.4, w: 68, h: 5, size_pt: 9, bold: true, color: "#ffffff" },
			{ id: "title", type: "text", text: "KARTU IDENTITAS", x: 14, y: 7.4, w: 68, h: 4, size_pt: 6.5, color: "#e3f0e8" },
			{ id: "photo", type: "photo", x: 4, y: 17, w: 20, h: 26, radius: 1.5 },
			{ id: "name", type: "field", field: "holder_name", x: 27, y: 17.5, w: 36, h: 6, size_pt: 9, bold: true, color: "#13241d" },
			{ id: "num", type: "field", field: "number", x: 27, y: 24, w: 36, h: 4.5, size_pt: 7, color: "#13241d" },
			{ id: "unit", type: "field", field: "unit", x: 27, y: 28.5, w: 36, h: 4.5, size_pt: 7, color: "#4b5d54" },
			{ id: "role", type: "field", field: "role", x: 27, y: 33, w: 36, h: 4.5, size_pt: 7, bold: true, color: "#0b6b4e" },
			{ id: "qr", type: "qr", x: 64.6, y: 21.5, w: 18, h: 18 },
			{ id: "uid", type: "field", field: "card_uid", x: 60, y: 40.5, w: 23, h: 3.5, size_pt: 5, align: "center", color: "#4b5d54" },
			{ id: "foot", type: "rect", x: 0, y: 49, w: 85.6, h: 5, fill: "#0b6b4e" },
			{ id: "valid", type: "field", field: "valid_until", x: 3, y: 49.6, w: 79.6, h: 3.8, size_pt: 5.5, align: "right", color: "#ffffff" },
		],
	};
}

export function defaultBack(): CardSide {
	return {
		background: "#ffffff",
		elements: [
			{ id: "band", type: "rect", x: 0, y: 0, w: 85.6, h: 3, fill: "#0b6b4e" },
			{ id: "head", type: "text", text: "KETENTUAN", x: 5, y: 6, w: 75.6, h: 5, size_pt: 8, bold: true, color: "#13241d" },
			{
				id: "rules",
				type: "text",
				text: "1. Kartu ini milik lembaga dan wajib dibawa selama kegiatan.\n2. Kartu tidak dapat dipindahtangankan.\n3. Bila menemukan kartu ini, mohon kembalikan ke kantor lembaga.",
				x: 5,
				y: 12,
				w: 52,
				h: 26,
				size_pt: 6,
				color: "#13241d",
			},
			{ id: "qr", type: "qr", x: 62, y: 12, w: 18, h: 18 },
			{ id: "inst", type: "field", field: "institution", x: 5, y: 44, w: 75.6, h: 4, size_pt: 6.5, bold: true, align: "center", color: "#0b6b4e" },
			{ id: "foot", type: "rect", x: 0, y: 51, w: 85.6, h: 3, fill: "#c9a227" },
		],
	};
}

/** Value shown for a data element. */
export function fieldValue(field: CardField | undefined, data: CardData | null, institution: string): string {
	if (!field) return "";
	if (!data) return field === "institution" ? institution || CARD_FIELDS.institution.sample : CARD_FIELDS[field].sample;
	switch (field) {
		case "holder_name":
			return data.holder_name;
		case "number":
			return data.number ?? "";
		case "role":
			return roleLabel(data.role);
		case "unit":
			return data.unit ?? "";
		case "card_uid":
			return data.card_uid ?? "";
		case "valid_until":
			return data.valid_until ? `Berlaku s.d. ${formatDate(data.valid_until)}` : "Berlaku selama aktif";
		case "institution":
			return institution;
	}
}

function formatDate(value: string): string {
	const date = new Date(`${value.slice(0, 10)}T00:00:00`);
	return Number.isNaN(date.getTime())
		? value
		: new Intl.DateTimeFormat("id-ID", { day: "numeric", month: "long", year: "numeric" }).format(date);
}

/** QR as one SVG path in a `0 0 n n` box (no HTML injection, crisp when printed). */
export function qrPath(payload: string): { size: number; path: string } {
	const qr = qrcode(0, "M");
	qr.addData(payload || "EDUTREN");
	qr.make();
	const n = qr.getModuleCount();
	let path = "";
	for (let row = 0; row < n; row++) {
		for (let col = 0; col < n; col++) {
			if (qr.isDark(row, col)) path += `M${col} ${row}h1v1h-1z`;
		}
	}
	return { size: n, path };
}
