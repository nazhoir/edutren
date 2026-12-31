// Card design model shared by the ID Card Studio, preview panel, and bulk print sheet.
// A design side is stored as `front_json` / `back_json` on `mod_id_card_templates`;
// positions and sizes are in millimetres.
import qrcode from "qrcode-generator";

export const CARD_SIZES = {
	CR80: { label: "Kartu ATM (85,6 × 54 mm)", width: 85.6, height: 54 },
	A7: { label: "Kartu gantung A7 (74 × 105 mm)", width: 74, height: 105 },
	CUSTOM: { label: "Ukuran sendiri (mm)", width: 85.6, height: 54 },
} as const;
export type CardSizeCode = keyof typeof CARD_SIZES;

export const CARD_CATEGORIES = [
	["GENERAL", "Umum"],
	["STUDENT", "Siswa / Mahasiswa"],
	["EMPLOYEE", "Pegawai / Guru"],
	["MEMBER", "Anggota"],
	["VISITOR", "Tamu / acara"],
] as const;

export const CARD_FIELDS = {
	holder_name: { label: "Nama lengkap", sample: "Ahmad Fauzan" },
	number: { label: "Nomor anggota / NIS / NIP", sample: "2026.07.0123" },
	role: { label: "Peran (siswa atau pegawai)", sample: "Siswa" },
	unit: { label: "Kelas / jabatan", sample: "VII A" },
	joined_at: { label: "Tanggal bergabung", sample: "15 Juli 2026" },
	valid_until: { label: "Masa berlaku", sample: "Berlaku s.d. 30 Juni 2029" },
	card_uid: { label: "Nomor chip kartu (UID)", sample: "0193F2A7C1" },
	institution: { label: "Nama lembaga", sample: "MTs Contoh" },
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
	text: "Teks bebas",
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

/** The limits of the number fields; a stored value outside them is moved to the nearest. */
export const ELEMENT_LIMITS = {
	x: [-10, 300],
	y: [-10, 300],
	w: [0.5, 300],
	h: [0.3, 300],
	rotation: [-360, 360],
	opacity: [0.05, 1],
	size_pt: [4, 32],
	radius: [0, 60],
} as const satisfies Partial<Record<keyof CardElement, readonly [number, number]>>;
export type ElementNumber = keyof typeof ELEMENT_LIMITS;

export const TEXT_MAX = 240;
export const QR_LABEL_MAX = 40;

export function limitNumber(prop: ElementNumber, value: unknown, fallback: number): number {
	const [min, max] = ELEMENT_LIMITS[prop];
	return clamp(value, min, max, fallback);
}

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
			x: limitNumber("x", e.x, 0),
			y: limitNumber("y", e.y, 0),
			w: limitNumber("w", e.w, 20),
			h: limitNumber("h", e.h, 6),
			rotation: limitNumber("rotation", e.rotation, 0),
			opacity: limitNumber("opacity", e.opacity, 1),
			locked: e.locked === true,
			text: typeof e.text === "string" ? e.text.slice(0, TEXT_MAX) : undefined,
			field:
				typeof e.field === "string" && e.field in CARD_FIELDS
					? (e.field as CardField)
					: undefined,
			src,
			size_pt: limitNumber("size_pt", e.size_pt, 8),
			font_family: typeof e.font_family === "string" ? e.font_family : undefined,
			bold: e.bold === true,
			italic: e.italic === true,
			color: typeof e.color === "string" && HEX.test(e.color) ? e.color : undefined,
			align: e.align === "center" || e.align === "right" ? e.align : "left",
			fill: typeof e.fill === "string" && HEX.test(e.fill) ? e.fill : undefined,
			stroke: typeof e.stroke === "string" && HEX.test(e.stroke) ? e.stroke : undefined,
			stroke_width: clamp(e.stroke_width, 0, 5, 0),
			radius: limitNumber("radius", e.radius, 0),
			qr_color: typeof e.qr_color === "string" && HEX.test(e.qr_color) ? e.qr_color : undefined,
			qr_bg: typeof e.qr_bg === "string" && HEX.test(e.qr_bg) ? e.qr_bg : undefined,
			qr_ecc:
				e.qr_ecc === "L" || e.qr_ecc === "M" || e.qr_ecc === "Q" || e.qr_ecc === "H"
					? e.qr_ecc
					: "M",
			qr_label: typeof e.qr_label === "string" ? e.qr_label.slice(0, QR_LABEL_MAX) : undefined,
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

/** The starter front of an upright card (54 × 85.6 mm). */
function uprightFront(): CardSide {
	return {
		background: "#ffffff",
		orientation: "portrait",
		elements: [
			{ id: "band", type: "rect", x: 0, y: 0, w: 54, h: 15, fill: "#0b6b4e" },
			{ id: "accent", type: "rect", x: 0, y: 15, w: 54, h: 1, fill: "#e9a23b" },
			{ id: "logo", type: "logo", x: 3, y: 3, w: 9, h: 9 },
			{ id: "inst", type: "field", field: "institution", x: 14, y: 3, w: 38, h: 5, size_pt: 8, bold: true, color: "#ffffff" },
			{ id: "title", type: "text", text: "KARTU IDENTITAS", x: 14, y: 8.4, w: 38, h: 4, size_pt: 6, color: "#e3f0e8" },
			{ id: "photo", type: "photo", x: 17.5, y: 18.5, w: 19, h: 25, radius: 1.5 },
			{ id: "name", type: "field", field: "holder_name", x: 3, y: 45, w: 48, h: 5.5, size_pt: 8.5, bold: true, align: "center", color: "#13241d" },
			{ id: "num", type: "field", field: "number", x: 3, y: 51, w: 48, h: 4, size_pt: 6.8, align: "center", color: "#13241d" },
			{ id: "unit", type: "field", field: "unit", x: 3, y: 55.2, w: 48, h: 4, size_pt: 6.5, align: "center", color: "#4b5d54" },
			{ id: "role", type: "field", field: "role", x: 3, y: 59.4, w: 48, h: 4, size_pt: 6.5, bold: true, align: "center", color: "#0b6b4e" },
			{ id: "qr", type: "qr", x: 4, y: 64.8, w: 14, h: 14, qr_ecc: "M" },
			{ id: "bc", type: "barcode", barcode_field: "number", x: 21, y: 67, w: 30, h: 9, barcode_show_text: true },
			{ id: "foot", type: "rect", x: 0, y: 80.6, w: 54, h: 5, fill: "#0b6b4e" },
			{ id: "valid", type: "field", field: "valid_until", x: 2, y: 81.2, w: 50, h: 3.8, size_pt: 5.5, align: "center", color: "#ffffff" },
		],
	};
}

function uprightBack(): CardSide {
	const flat = defaultBack();
	const rules = flat.elements.find((e) => e.id === "rules")?.text;
	return {
		background: "#ffffff",
		elements: [
			{ id: "band", type: "rect", x: 0, y: 0, w: 54, h: 3, fill: "#0b6b4e" },
			{ id: "head", type: "text", text: "KETENTUAN", x: 4, y: 7, w: 46, h: 5, size_pt: 8, bold: true, color: "#13241d" },
			{ id: "rules", type: "text", text: rules, x: 4, y: 13, w: 46, h: 30, size_pt: 6, color: "#13241d" },
			{ id: "qr", type: "qr", x: 18, y: 47, w: 18, h: 18, qr_ecc: "M", qr_label: "Verifikasi" },
			{ id: "inst", type: "field", field: "institution", x: 3, y: 74, w: 48, h: 4, size_pt: 6.5, bold: true, align: "center", color: "#0b6b4e" },
			{ id: "foot", type: "rect", x: 0, y: 82.6, w: 54, h: 3, fill: "#e9a23b" },
		],
	};
}

const tenth = (n: number) => Math.round(n * 10) / 10;
/** Drawn in proportion: a stretched QR or photo is unusable. */
const KEEPS_SHAPE = new Set<ElementType>(["qr", "barcode", "logo", "photo", "signature", "stamp", "image", "circle"]);

function scaleSide(side: CardSide, sx: number, sy: number): CardSide {
	if (sx === 1 && sy === 1) return side;
	const s = Math.min(sx, sy);
	return {
		...side,
		elements: side.elements.map((e) => {
			const whole = KEEPS_SHAPE.has(e.type);
			const w = e.w * (whole ? s : sx);
			const h = e.h * (whole ? s : sy);
			return {
				...e,
				x: tenth(Math.max(0, e.x * sx + (e.w * sx - w) / 2)),
				y: tenth(Math.max(0, e.y * sy + (e.h * sy - h) / 2)),
				w: limitNumber("w", tenth(w), 0.5),
				h: limitNumber("h", tenth(h), 0.3),
				...(e.size_pt ? { size_pt: limitNumber("size_pt", tenth(e.size_pt * s), 8) } : {}),
			};
		}),
	};
}

export interface CardArea {
	width: number;
	height: number;
}

/** The starter design drawn for this card size, upright or lying. */
export function starterSide(which: "front" | "back", area: CardArea): CardSide {
	const upright = area.height > area.width;
	const base =
		which === "front"
			? upright
				? uprightFront()
				: defaultFront()
			: upright
				? uprightBack()
				: defaultBack();
	return scaleSide(base, area.width / (upright ? 54 : 85.6), area.height / (upright ? 85.6 : 54));
}

/** Whether nobody changed the starter design yet, so it may follow a new card size. */
export function isStarter(which: "front" | "back", side: CardSide, area: CardArea): boolean {
	const plain = (value: CardSide) => JSON.stringify(normalizeSide(value, value));
	return plain(side) === plain(starterSide(which, area));
}

/** Elements that would be cut off when the card is printed. */
export function outsideCard(side: CardSide, area: CardArea): CardElement[] {
	return side.elements.filter(
		(e) => e.x < -1 || e.y < -1 || e.x + e.w > area.width + 1 || e.y + e.h > area.height + 1,
	);
}

/** Shrinks a design until every element lies on the card. */
export function fitSide(side: CardSide, area: CardArea): CardSide {
	const right = Math.max(area.width, ...side.elements.map((e) => e.x + e.w));
	const bottom = Math.max(area.height, ...side.elements.map((e) => e.y + e.h));
	const fitted = scaleSide(side, area.width / right, area.height / bottom);
	return {
		...fitted,
		elements: fitted.elements.map((e) => ({ ...e, x: Math.max(0, e.x), y: Math.max(0, e.y) })),
	};
}

export interface StoredDesign {
	id: string;
	size_code: string;
	width_mm?: number | null;
	height_mm?: number | null;
	front_json: unknown;
	back_json: unknown;
	is_default?: boolean;
}

export interface CardDesign {
	front: CardSide;
	back: CardSide;
	size: CardArea;
}

/** The design to draw a card with: the asked one, else the main one, else the starter. */
export function designOf(designs: StoredDesign[], id: string | null | undefined): CardDesign {
	const stored =
		designs.find((d) => d.id === id) ?? designs.find((d) => d.is_default) ?? designs[0] ?? null;
	const front = normalizeSide(stored?.front_json, defaultFront());
	return {
		front,
		back: normalizeSide(stored?.back_json, defaultBack()),
		size: cardSize(stored?.size_code, front.orientation, stored?.width_mm, stored?.height_mm),
	};
}

/**
 * Pairs of member number and card UID, one per line. The heading line of a pasted table
 * is skipped; `incomplete` holds the numbers of the lines without a pair.
 */
export function parseUids(text: string) {
	const items: { number: string; card_uid: string }[] = [];
	const incomplete: number[] = [];
	text.split(/\r?\n/).forEach((line, index) => {
		if (!line.trim()) return;
		const [number = "", card_uid = ""] = line.split(/[;,\t]/).map((part) => part.trim());
		if (index === 0 && /[a-z]/i.test(number) && !/\d/.test(line)) return;
		if (number && card_uid) items.push({ number, card_uid });
		else incomplete.push(index + 1);
	});
	return { items, incomplete };
}

/** Text of a barcode; empty when the holder has no number, so no card carries a made-up code. */
export function barcodeValue(el: CardElement, data: CardData | null): string {
	if (!data) return el.barcode_field === "holder_name" ? "AHMAD FAUZAN" : "2026070123";
	if (el.barcode_field === "holder_name") return data.holder_name;
	if (el.barcode_field !== "number") return data.card_uid || data.number || "";
	// A made-up chip number is long: its bars would be too thin for a scanner.
	return data.number || (data.card_uid && data.card_uid.length <= 20 ? data.card_uid : "");
}

const SAME = 0.05;
export const sameSize = (a: CardArea, b: CardArea) =>
	Math.abs(a.width - b.width) < SAME && Math.abs(a.height - b.height) < SAME;

/** What stays empty on this card although the design asks for it, in words for the screen. */
export function missingParts(design: CardDesign, data: CardData, logo: string | null): string[] {
	const missing = new Set<string>();
	for (const el of [...design.front.elements, ...design.back.elements]) {
		if (el.type === "photo" && !data.photo_url) missing.add("foto");
		else if (el.type === "logo" && !el.src && !logo) missing.add("logo");
		else if (el.type === "signature" && !el.src) missing.add("tanda tangan");
		else if (el.type === "stamp" && !el.src) missing.add("stempel");
		else if (el.type === "image" && !el.src) missing.add("gambar");
		else if (el.type === "barcode" && !barcodeValue(el, data)) missing.add("isi barcode");
		else if (el.type === "field" && el.field === "number" && !data.number) missing.add("nomor induk");
	}
	return [...missing];
}

export interface Sheet {
	/** Printable area, inside the margins. */
	width: number;
	height: number;
	gap: number;
}

/** How cards are laid on a sheet. One slot is as large as the largest card of the batch. */
export function sheetGrid(slot: CardArea, sheet: Sheet) {
	const count = (room: number, one: number) =>
		Math.max(1, Math.floor((room + sheet.gap + SAME) / (one + sheet.gap)));
	return {
		cols: count(sheet.width, slot.width),
		rows: count(sheet.height, slot.height),
		fits: slot.width <= sheet.width + SAME && slot.height <= sheet.height + SAME,
	};
}

/**
 * Where a card lies on the sheet, in mm. The back is the front seen from behind: measured from the
 * other edge, so both sides meet on paper also when the batch holds cards of several sizes.
 */
export function cardPlace(index: number, card: CardArea, slot: CardArea, sheet: Sheet, back: boolean) {
	const { cols } = sheetGrid(slot, sheet);
	const used = cols * slot.width + (cols - 1) * sheet.gap;
	const left = Math.max(0, (sheet.width - used) / 2) + (index % cols) * (slot.width + sheet.gap);
	return {
		left: back ? sheet.width - left - card.width : left,
		top: Math.floor(index / cols) * (slot.height + sheet.gap),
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
