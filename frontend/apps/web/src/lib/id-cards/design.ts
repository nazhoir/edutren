// Card design model shared by the ID Card Studio, preview panel, and bulk print sheet.
// A design side is stored as `front_json` / `back_json` on `mod_id_card_templates`;
// positions and sizes are in millimetres.
import qrcode from "qrcode-generator";

export const CARD_SIZES = {
	CR80: { label: "CR80 · Kartu ATM (85,6 × 54 mm)", width: 85.6, height: 54 },
	A7: { label: "A7 · Lanyard (74 × 105 mm)", width: 74, height: 105 },
	CUSTOM: { label: "Kustom (mm)", width: 85.6, height: 54 },
} as const;
export type CardSizeCode = keyof typeof CARD_SIZES;

export const CARD_CATEGORIES = [
	["GENERAL", "Umum"],
	["STUDENT", "Siswa / Mahasiswa"],
	["EMPLOYEE", "Pegawai / Guru"],
	["MEMBER", "Anggota"],
	["VISITOR", "Tamu / Event"],
] as const;

export const CARD_FIELDS = {
	holder_name: { label: "Nama lengkap ({nama})", sample: "Ahmad Fauzan" },
	number: { label: "Nomor anggota / NIS / NIP ({nomor_anggota})", sample: "2026.07.0123" },
	role: { label: "Jabatan / peran ({jabatan})", sample: "Siswa" },
	unit: { label: "Divisi / kelas ({divisi})", sample: "VII A" },
	joined_at: { label: "Tanggal bergabung ({tanggal_bergabung})", sample: "15 Juli 2026" },
	valid_until: { label: "Masa berlaku ({masa_berlaku})", sample: "30 Juni 2029" },
	card_uid: { label: "UID kartu", sample: "0193F2A7C1" },
	institution: { label: "Nama & alamat lembaga", sample: "MTs Contoh" },
} as const;
export type CardField = keyof typeof CARD_FIELDS;

export type ElementType =
	| "text"
	| "field"
	| "qr"
	| "barcode"
	| "logo"
	| "photo"
	| "signature"
	| "stamp"
	| "image"
	| "rect"
	| "circle"
	| "line";

export const ELEMENT_LABELS: Record<ElementType, string> = {
	text: "Teks kustom",
	field: "Data anggota",
	qr: "Kode QR",
	barcode: "Barcode (Code 128)",
	logo: "Logo lembaga",
	photo: "Foto profil",
	signature: "Tanda tangan",
	stamp: "Stempel",
	image: "Gambar bebas",
	rect: "Persegi panjang",
	circle: "Lingkaran / elips",
	line: "Garis",
};

export interface CardElement {
	id: string;
	type: ElementType;
	x: number;
	y: number;
	w: number;
	h: number;
	rotation?: number;
	opacity?: number;
	locked?: boolean;
	text?: string;
	field?: CardField;
	src?: string;
	size_pt?: number;
	font_family?: string;
	bold?: boolean;
	italic?: boolean;
	color?: string;
	align?: "left" | "center" | "right";
	fill?: string;
	stroke?: string;
	stroke_width?: number;
	radius?: number;
	qr_color?: string;
	qr_bg?: string;
	qr_ecc?: "L" | "M" | "Q" | "H";
	qr_label?: string;
	barcode_field?: "card_uid" | "number" | "holder_name";
	barcode_show_text?: boolean;
}

export interface CardSide {
	background?: string;
	bg_image?: string;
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
	joined_at?: string | null;
	qr_payload?: string | null;
	public_token?: string | null;
	verify_url?: string | null;
	photo_url?: string | null;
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

export function cardSize(
	code: string | null | undefined,
	orientation: "landscape" | "portrait" = "landscape",
	customWidthMm?: number | null,
	customHeightMm?: number | null,
) {
	if (code === "CUSTOM" && customWidthMm && customHeightMm) {
		const w = Math.min(300, Math.max(30, customWidthMm));
		const h = Math.min(300, Math.max(30, customHeightMm));
		return orientation === "portrait" && w > h
			? { width: h, height: w }
			: orientation === "landscape" && h > w
				? { width: h, height: w }
				: { width: w, height: h };
	}
	const size = CARD_SIZES[(code ?? "CR80") as CardSizeCode] ?? CARD_SIZES.CR80;
	const long = Math.max(size.width, size.height);
	const short = Math.min(size.width, size.height);
	return orientation === "portrait"
		? { width: short, height: long }
		: { width: long, height: short };
}

const HEX = /^#[0-9a-fA-F]{6}$/;
const SAFE_DATA_IMG = /^data:image\/(?:png|jpeg|webp|svg\+xml);base64,/;
const clamp = (value: unknown, min: number, max: number, fallback: number) =>
	typeof value === "number" && Number.isFinite(value)
		? Math.min(max, Math.max(min, value))
		: fallback;

/** Reads a stored side; unknown values are dropped so a broken design still renders. */
export function normalizeSide(value: unknown, fallback: CardSide): CardSide {
	if (typeof value !== "object" || value === null || Array.isArray(value)) return fallback;
	const raw = value as Record<string, unknown>;
	if (!Array.isArray(raw.elements)) return fallback;
	const elements: CardElement[] = [];
	for (const item of raw.elements.slice(0, 120)) {
		if (typeof item !== "object" || item === null) continue;
		const e = item as Record<string, unknown>;
		if (typeof e.type !== "string" || !(e.type in ELEMENT_LABELS)) continue;
		const src =
			typeof e.src === "string" && SAFE_DATA_IMG.test(e.src) ? e.src : undefined;
		elements.push({
			id: typeof e.id === "string" ? e.id : newElementId(),
			type: e.type as ElementType,
			x: clamp(e.x, -10, 300, 0),
			y: clamp(e.y, -10, 300, 0),
			w: clamp(e.w, 0.5, 300, 20),
			h: clamp(e.h, 0.3, 300, 6),
			rotation: clamp(e.rotation, -360, 360, 0),
			opacity: clamp(e.opacity, 0.05, 1, 1),
			locked: e.locked === true,
			text: typeof e.text === "string" ? e.text.slice(0, 240) : undefined,
			field:
				typeof e.field === "string" && e.field in CARD_FIELDS
					? (e.field as CardField)
					: undefined,
			src,
			size_pt: clamp(e.size_pt, 4, 32, 8),
			font_family: typeof e.font_family === "string" ? e.font_family : undefined,
			bold: e.bold === true,
			italic: e.italic === true,
			color: typeof e.color === "string" && HEX.test(e.color) ? e.color : undefined,
			align: e.align === "center" || e.align === "right" ? e.align : "left",
			fill: typeof e.fill === "string" && HEX.test(e.fill) ? e.fill : undefined,
			stroke: typeof e.stroke === "string" && HEX.test(e.stroke) ? e.stroke : undefined,
			stroke_width: clamp(e.stroke_width, 0, 5, 0),
			radius: clamp(e.radius, 0, 60, 0),
			qr_color: typeof e.qr_color === "string" && HEX.test(e.qr_color) ? e.qr_color : undefined,
			qr_bg: typeof e.qr_bg === "string" && HEX.test(e.qr_bg) ? e.qr_bg : undefined,
			qr_ecc:
				e.qr_ecc === "L" || e.qr_ecc === "M" || e.qr_ecc === "Q" || e.qr_ecc === "H"
					? e.qr_ecc
					: "M",
			qr_label: typeof e.qr_label === "string" ? e.qr_label.slice(0, 40) : undefined,
			barcode_field:
				e.barcode_field === "number" || e.barcode_field === "holder_name"
					? e.barcode_field
					: "card_uid",
			barcode_show_text: e.barcode_show_text !== false,
		});
	}
	return {
		background:
			typeof raw.background === "string" && HEX.test(raw.background)
				? raw.background
				: "#ffffff",
		bg_image:
			typeof raw.bg_image === "string" && SAFE_DATA_IMG.test(raw.bg_image)
				? raw.bg_image
				: undefined,
		elements,
		orientation: raw.orientation === "portrait" ? "portrait" : "landscape",
	};
}

/** Starter design: green band with logo and institution, photo, holder data, QR, barcode. */
export function defaultFront(): CardSide {
	return {
		background: "#ffffff",
		orientation: "landscape",
		elements: [
			{ id: "band", type: "rect", x: 0, y: 0, w: 85.6, h: 13, fill: "#0b6b4e" },
			{ id: "accent", type: "rect", x: 0, y: 13, w: 85.6, h: 1, fill: "#e9a23b" },
			{ id: "logo", type: "logo", x: 3, y: 2, w: 9, h: 9 },
			{ id: "inst", type: "field", field: "institution", x: 14, y: 2.4, w: 68, h: 5, size_pt: 9, bold: true, color: "#ffffff" },
			{ id: "title", type: "text", text: "KARTU IDENTITAS", x: 14, y: 7.4, w: 68, h: 4, size_pt: 6.5, color: "#e3f0e8" },
			{ id: "photo", type: "photo", x: 4, y: 16.5, w: 19, h: 25, radius: 1.5 },
			{ id: "name", type: "field", field: "holder_name", x: 26, y: 16.5, w: 37, h: 5.5, size_pt: 8.5, bold: true, color: "#13241d" },
			{ id: "num", type: "field", field: "number", x: 26, y: 22.5, w: 37, h: 4, size_pt: 6.8, color: "#13241d" },
			{ id: "unit", type: "field", field: "unit", x: 26, y: 26.8, w: 37, h: 4, size_pt: 6.5, color: "#4b5d54" },
			{ id: "role", type: "field", field: "role", x: 26, y: 31.2, w: 37, h: 4, size_pt: 6.5, bold: true, color: "#0b6b4e" },
			{ id: "bc", type: "barcode", barcode_field: "number", x: 26, y: 36.5, w: 36, h: 8.5, barcode_show_text: true },
			{ id: "qr", type: "qr", x: 64.6, y: 19.5, w: 18, h: 18, qr_ecc: "M" },
			{ id: "uid", type: "field", field: "card_uid", x: 60, y: 38.5, w: 23, h: 3.5, size_pt: 4.8, align: "center", color: "#4b5d54" },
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
				h: 24,
				size_pt: 6,
				color: "#13241d",
			},
			{ id: "qr", type: "qr", x: 62, y: 12, w: 18, h: 18, qr_ecc: "M", qr_label: "Verifikasi" },
			{ id: "inst", type: "field", field: "institution", x: 5, y: 44, w: 75.6, h: 4, size_pt: 6.5, bold: true, align: "center", color: "#0b6b4e" },
			{ id: "foot", type: "rect", x: 0, y: 51, w: 85.6, h: 3, fill: "#e9a23b" },
		],
	};
}

/** Value shown for a data element. */
export function fieldValue(
	field: CardField | undefined,
	data: CardData | null,
	institution: string,
): string {
	if (!field) return "";
	if (!data)
		return field === "institution"
			? institution || CARD_FIELDS.institution.sample
			: CARD_FIELDS[field].sample;
	switch (field) {
		case "holder_name":
			return data.holder_name;
		case "number":
			return data.number ?? "";
		case "role":
			return roleLabel(data.role);
		case "unit":
			return data.unit ?? "";
		case "joined_at":
			return data.joined_at ? formatDate(data.joined_at) : "-";
		case "card_uid":
			return data.card_uid ?? "";
		case "valid_until":
			return data.valid_until
				? `Berlaku s.d. ${formatDate(data.valid_until)}`
				: "Berlaku selama aktif";
		case "institution":
			return institution;
	}
}

function formatDate(value: string): string {
	const date = new Date(`${value.slice(0, 10)}T00:00:00`);
	return Number.isNaN(date.getTime())
		? value
		: new Intl.DateTimeFormat("id-ID", {
				day: "numeric",
				month: "long",
				year: "numeric",
			}).format(date);
}

/** QR as one SVG path in a `0 0 n n` box (no HTML injection, crisp when printed). */
export function qrPath(
	payload: string,
	ecc: "L" | "M" | "Q" | "H" = "M",
): { size: number; path: string } {
	const qr = qrcode(0, ecc);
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
