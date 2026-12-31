// Shared types and helpers for the Letter Builder Studio.
import type { FontKey, Margins, PaperCode } from "../../../print/profile";

export const LETTER_CATEGORIES = [
	["UNDANGAN", "Undangan"],
	["KEPUTUSAN", "Keputusan (SK)"],
	["KETERANGAN", "Keterangan"],
	["TUGAS", "Tugas"],
	["PERMOHONAN", "Permohonan"],
	["PEMBERITAHUAN", "Pemberitahuan"],
	["EDARAN", "Edaran"],
	["REKOMENDASI", "Rekomendasi"],
	["BERITA_ACARA", "Berita Acara"],
	["PANGGILAN", "Panggilan"],
	["IZIN", "Izin"],
	["MUTASI", "Mutasi"],
] as const;

export const OPENING_PHRASE_PRESETS = [
	"Mengetahui,",
	"Hormat kami,",
	"Ditetapkan di,",
	"Atas nama,",
	"An. Ketua,",
	"Plt. Ketua,",
	"Yang bertanda tangan,",
] as const;

export const LETTER_STATUS_LABELS: Record<string, string> = {
	DRAFT: "Draf",
	PENDING: "Menunggu",
	FINAL: "Final",
	APPROVED: "Disetujui",
	SIGNED: "Ditandatangani",
	PUBLISHED: "Terbit",
	REVOKED: "Dicabut",
	CANCELLED: "Dibatalkan",
};

export interface SignerBlock {
	id: string;
	user_id?: string;
	step_order?: number;
	opening_phrase: string;
	role_title: string;
	full_name: string;
	identity_label: string;
	identity_number: string;
	rank_title: string;
	signature_url: string;
	signature_height_mm: number;
	stamp_url: string;
	stamp_size_mm: number;
	stamp_offset_x_mm: number;
	stamp_offset_y_mm: number;
	extra_info: string;
	align: "left" | "center" | "right";
}

export interface SignerStatusRecord {
	id: string;
	document_id: string;
	signer_user_id?: string | null;
	signer_name: string;
	signer_role?: string | null;
	step_order: number;
	status: string;
	signed_at?: string | null;
	note?: string | null;
}

export interface LetterQrConfig {
	show: boolean;
	size_mm: number;
	position: "left" | "center" | "right";
	/** When true, QR is rendered freely at `(x_mm, y_mm)` from top-left of content area. */
	free_position?: boolean;
	x_mm?: number;
	y_mm?: number;
	error_correction: "L" | "M" | "Q" | "H";
	color: string;
	logo_url: string;
	label: string;
}

export interface LetterDesign {
	paper: PaperCode;
	custom_width_mm: number;
	custom_height_mm: number;
	orientation: "portrait" | "landscape";
	margin_mm: Margins;
	font_family: FontKey;
	font_size_pt: number;
	line_height: number;
	place: string;
	signer_layout: "side_by_side" | "stacked";
	signer_gap_mm: number;
	show_page_numbers: boolean;
	show_letterhead: boolean;
}

export interface LetterheadRecord {
	id: string;
	name: string;
	mode: "MANUAL" | "IMAGE";
	config_json: Record<string, unknown>;
	is_default: boolean;
}

export interface SignerProfileRecord {
	id: string;
	label: string;
	opening_phrase: string | null;
	role_title: string;
	full_name: string;
	identity_label: string | null;
	identity_number: string | null;
	rank_title: string | null;
	signature_asset_id: string | null;
	stamp_asset_id: string | null;
	extra_info: string | null;
	is_default: boolean;
}

export interface LetterAssetRecord {
	id: string;
	kind: "LETTERHEAD" | "LOGO" | "SIGNATURE" | "STAMP" | "QR_LOGO" | "BODY_IMAGE";
	name: string;
	mime_type: string;
	size_bytes: number;
	sha256_hex: string;
	data_url: string;
	created_at: string;
}

export interface LetterTemplateRecord {
	id: string;
	name: string;
	category: string;
	description?: string | null;
	classification_code: string;
	body: string;
	signer_role: string;
	requestable: boolean;
	requires_approval: boolean;
	status: string;
	is_favorite?: boolean;
	is_default?: boolean;
	access_role?: string | null;
	letterhead_id?: string | null;
	number_kind?: string | null;
	design_json?: Partial<LetterDesign>;
	signers_json?: Partial<SignerBlock>[];
	qr_config_json?: Partial<LetterQrConfig>;
	header_text?: string | null;
	footer_text?: string | null;
}

export interface LetterRevisionRecord {
	id: string;
	letter_id: string;
	version_no: number;
	status: string;
	title: string;
	body: string;
	change_note: string | null;
	created_at: string;
}

export interface LetterRecord {
	id: string;
	letter_number: string;
	title: string;
	body: string;
	status: string;
	template_id: string | null;
	recipient: string | null;
	recipient_role?: string | null;
	recipient_address?: string | null;
	attachment?: string | null;
	classification_code: string | null;
	letter_date: string | null;
	letterhead_id?: string | null;
	design_json?: Partial<LetterDesign>;
	signers_json?: Partial<SignerBlock>[];
	qr_config_json?: Partial<LetterQrConfig>;
	header_text?: string | null;
	footer_text?: string | null;
	number_manual?: boolean;
	verification_token?: string | null;
	version_no?: number;
	revised_from_id?: string | null;
	sign_document_id: string | null;
	signers_status?: SignerStatusRecord[];
	cancellation_reason?: string | null;
	created_at: string;
}

export function defaultDesign(): LetterDesign {
	return {
		paper: "A4",
		custom_width_mm: 210,
		custom_height_mm: 297,
		orientation: "portrait",
		margin_mm: { top: 20, right: 20, bottom: 20, left: 25 },
		font_family: "times_new_roman",
		font_size_pt: 11,
		line_height: 1.45,
		place: "",
		signer_layout: "side_by_side",
		signer_gap_mm: 8,
		show_page_numbers: true,
		show_letterhead: true,
	};
}

export function defaultQrConfig(): LetterQrConfig {
	return {
		show: true,
		size_mm: 24,
		position: "left",
		free_position: false,
		x_mm: 0,
		y_mm: 0,
		error_correction: "M",
		color: "#000000",
		logo_url: "",
		label: "Pindai untuk verifikasi",
	};
}

export function newSignerBlock(
	role = "Kepala Lembaga",
	name = "",
	stepOrder = 1,
): SignerBlock {
	return {
		id: `sg${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`,
		user_id: "",
		step_order: stepOrder,
		opening_phrase: "Hormat kami,",
		role_title: role,
		full_name: name,
		identity_label: "NIP",
		identity_number: "",
		rank_title: "",
		signature_url: "",
		signature_height_mm: 18,
		stamp_url: "",
		stamp_size_mm: 24,
		stamp_offset_x_mm: -14,
		stamp_offset_y_mm: -6,
		extra_info: "",
		align: "right",
	};
}

export function normalizeSigners(raw: unknown): SignerBlock[] {
	if (!Array.isArray(raw)) return [];
	return raw
		.filter((item): item is Record<string, unknown> => typeof item === "object" && item !== null)
		.map((item, idx) => ({
			id: typeof item.id === "string" && item.id ? item.id : newSignerBlock().id,
			user_id: typeof item.user_id === "string" ? item.user_id : "",
			step_order:
				typeof item.step_order === "number" && Number.isFinite(item.step_order)
					? Math.max(1, Math.round(item.step_order))
					: idx + 1,
			opening_phrase: typeof item.opening_phrase === "string" ? item.opening_phrase : "",
			role_title: typeof item.role_title === "string" ? item.role_title : "",
			full_name: typeof item.full_name === "string" ? item.full_name : "",
			identity_label: typeof item.identity_label === "string" ? item.identity_label : "NIP",
			identity_number: typeof item.identity_number === "string" ? item.identity_number : "",
			rank_title: typeof item.rank_title === "string" ? item.rank_title : "",
			signature_url: typeof item.signature_url === "string" ? item.signature_url : "",
			signature_height_mm:
				typeof item.signature_height_mm === "number" ? item.signature_height_mm : 18,
			stamp_url: typeof item.stamp_url === "string" ? item.stamp_url : "",
			stamp_size_mm: typeof item.stamp_size_mm === "number" ? item.stamp_size_mm : 24,
			stamp_offset_x_mm:
				typeof item.stamp_offset_x_mm === "number" ? item.stamp_offset_x_mm : -14,
			stamp_offset_y_mm:
				typeof item.stamp_offset_y_mm === "number" ? item.stamp_offset_y_mm : -6,
			extra_info: typeof item.extra_info === "string" ? item.extra_info : "",
			align:
				item.align === "left" || item.align === "center" ? item.align : "right",
		}));
}

export const LETTERHEAD_MODE_LABELS = { MANUAL: "Teks", IMAGE: "Gambar" } as const;

export const ASSET_KIND_LABELS: Record<LetterAssetRecord["kind"], string> = {
	LETTERHEAD: "Gambar kop",
	LOGO: "Logo",
	SIGNATURE: "Tanda tangan",
	STAMP: "Stempel",
	QR_LOGO: "Logo tengah QR",
	BODY_IMAGE: "Gambar isi surat",
};

export const categoryLabel = (category: string): string =>
	LETTER_CATEGORIES.find(([key]) => key === category)?.[1] ?? category;

/** A typed number kept between its limits; an emptied field goes back to `fallback`. */
const within = (value: unknown, min: number, max: number, fallback: number): number =>
	typeof value === "number" && Number.isFinite(value)
		? Math.min(max, Math.max(min, value))
		: fallback;

/** The limits the number fields show, applied once the writer leaves a field. */
export function tidyDesign(design: LetterDesign): LetterDesign {
	const base = defaultDesign();
	const margin = (side: keyof Margins) =>
		within(design.margin_mm?.[side], 0, 50, base.margin_mm[side]);
	return {
		...design,
		custom_width_mm: within(design.custom_width_mm, 80, 600, base.custom_width_mm),
		custom_height_mm: within(design.custom_height_mm, 80, 600, base.custom_height_mm),
		margin_mm: {
			top: margin("top"),
			right: margin("right"),
			bottom: margin("bottom"),
			left: margin("left"),
		},
		font_size_pt: within(design.font_size_pt, 8, 16, base.font_size_pt),
		line_height: within(design.line_height, 1, 2.5, base.line_height),
		signer_gap_mm: within(design.signer_gap_mm, 2, 40, base.signer_gap_mm),
	};
}

export function tidyQr(qr: LetterQrConfig, widthMm: number, heightMm: number): LetterQrConfig {
	const size = within(qr.size_mm, 14, 55, defaultQrConfig().size_mm);
	return {
		...qr,
		size_mm: size,
		x_mm: within(qr.x_mm, 0, Math.max(0, widthMm - size), 0),
		y_mm: within(qr.y_mm, 0, Math.max(0, heightMm - size), 0),
	};
}

export function tidySigner(signer: SignerBlock): SignerBlock {
	const base = newSignerBlock();
	return {
		...signer,
		signature_height_mm: within(signer.signature_height_mm, 8, 45, base.signature_height_mm),
		stamp_size_mm: within(signer.stamp_size_mm, 10, 50, base.stamp_size_mm),
		stamp_offset_x_mm: within(signer.stamp_offset_x_mm, -40, 40, base.stamp_offset_x_mm),
		stamp_offset_y_mm: within(signer.stamp_offset_y_mm, -30, 30, base.stamp_offset_y_mm),
	};
}

/** A block nobody filled in yet; a stored signer takes its place instead of standing beside it. */
export const isBlankSigner = (signer: SignerBlock): boolean =>
	!signer.user_id && !signer.full_name.trim() && !signer.identity_number.trim();

export interface BulkRecipient {
	name: string;
	role: string | null;
	address: string | null;
}

/**
 * One recipient per line: name; position; address. Only a semicolon or a tab (pasted from
 * a spreadsheet) separates them, because names carry commas ("Siti Aminah, S.Pd.").
 */
export function parseRecipients(text: string): BulkRecipient[] {
	return text
		.split(/\r?\n/)
		.map((line) => line.split(/[;\t]/).map((part) => part.trim()))
		.filter(([name]) => Boolean(name))
		.map(([name = "", role = "", ...address]) => ({
			name,
			role: role || null,
			address: address.filter(Boolean).join("; ") || null,
		}));
}
