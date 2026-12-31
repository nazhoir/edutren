import type { AdmissionWave } from "@edutren/api-client";

export interface PublicBlock {
	block_type: string;
	content: Record<string, unknown>;
	position: number;
}

export interface PublicPage {
	slug: string;
	title: string;
	seo: Record<string, unknown>;
	blocks: PublicBlock[];
}

export interface PublicWebsite {
	name: string;
	slug: string;
	theme: Record<string, unknown>;
	pages: PublicPage[];
}

export interface PublicPostSummary {
	slug: string;
	title: string;
	excerpt: string | null;
	published_at: string | null;
}

export interface PublicPostDetail extends PublicPostSummary {
	body: string;
}

/** Free-form CMS block; take the text that can be shown without raw HTML. */
export function blockText(content: Record<string, unknown>): string {
	for (const key of ["text", "body", "value", "content"]) {
		const value = content[key];
		if (typeof value === "string" && value.trim()) {
			return value;
		}
	}
	// CMS HTML is rendered as text so it does not open an XSS path on the public site.
	if (typeof content.html === "string") {
		return content.html
			.replace(/<[^>]*>/g, " ")
			.replace(/\s+/g, " ")
			.trim();
	}
	return "";
}

/** Image and gallery blocks list addresses one per line; the other lines are the caption. */
export function blockImages(block: PublicBlock): {
	images: string[];
	text: string;
} {
	const text = blockText(block.content);
	if (!["image", "gallery"].includes(block.block_type))
		return { images: [], text };
	const lines = text.split("\n").map((line) => line.trim());
	const isImage = (line: string) => /^https:\/\/\S+$/.test(line);
	return {
		images: lines.filter(isImage),
		text: lines.filter((line) => line && !isImage(line)).join("\n"),
	};
}

/** Host context for public pages (`GET /public/host-context`). */
export interface HostSite {
	workspace_name: string | null;
	/** Active modules that have a public page in the Host's workspace. */
	public_modules: string[];
	/** Target institution for PPDB/PMB registration; null when not open. */
	admission_institution_id: string | null;
	/** Someone takes applications at this address, so `/admission` exists. */
	admission_available: boolean;
	brand: HostBrand | null;
}

/** Workspace brand from the dashboard. Image paths are relative to the API base. */
export interface HostBrand {
	display_name: string;
	primary_color: string;
	logo_path: string | null;
	icon_path: string | null;
	/** The web app may be installed under this name and icon. */
	pwa: boolean;
}

/** Same-origin URL of a brand image, through the `/api` proxy. */
export function brandImageUrl(path: string): string {
	return `/api/v1${path}`;
}

/** Black or white, whichever is easier to read on the brand color (WCAG contrast). */
export function textOn(color: string): "#FFFFFF" | "#0F172A" {
	const [r, g, b] = [1, 3, 5].map((at) => {
		const c = Number.parseInt(color.slice(at, at + 2), 16) / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
	// #0F172A has a luminance of 0.0088.
	return 1.05 / (luminance + 0.05) >= (luminance + 0.05) / 0.0588
		? "#FFFFFF"
		: "#0F172A";
}

export const EMPTY_HOST_SITE: HostSite = {
	workspace_name: null,
	public_modules: [],
	admission_institution_id: null,
	admission_available: false,
	brand: null,
};

/** An institution that takes applications online, with the waves open today. */
export interface AdmissionInstitution {
	id: string;
	code: string;
	name: string;
	waves: AdmissionWave[];
}

export interface VerifyResult {
	id: string;
	title: string;
	verdict: "SAH_DAN_TERSEGEL" | "DICABUT" | "BERKAS_TIDAK_COCOK";
	status: string;
	sha256_hex: string;
	pdf_sha256: string | null;
	signed_at: string;
	signer_ip: string | null;
	revoked_at: string | null;
	uploaded_sha256?: string;
	file_matches_seal?: boolean;
	letter_number?: string | null;
	category?: string | null;
	letter_date?: string | null;
	subject?: string | null;
	signer_names?: string[] | null;
	issuer_name?: string | null;
}

/** A payment receipt as anyone holding the paper may see it. */
export interface ReceiptVerifyResult {
	id: string;
	receipt_number: string;
	issuer_name: string;
	paid_at: string;
	amount_minor: number;
	remaining_minor: number;
	channel: string;
	invoice_number: string;
	invoice_title: string | null;
	payer_masked: string;
	credited_minor: number;
}

export interface CardVerifyResult {
	holder_name: string;
	role: string;
	number: string | null;
	unit: string | null;
	status: "ACTIVE" | "EXPIRED" | "REVOKED" | string;
	verdict: "AKTIF" | "KEDALUWARSA" | "DICABUT" | "TIDAK_AKTIF" | string;
	valid_until: string | null;
	issued_at: string;
	card_version: number;
	card_uid_masked: string | null;
	issuer_name: string | null;
	show_photo_on_verify: boolean;
	photo_url: string | null;
}

export interface RepositoryItem {
	id: string;
	item_type: string;
	title: string;
	authors: string;
	abstract_text: string | null;
	keywords: string | null;
	created_at: string;
}

export interface PublicArticle {
	id: string;
	title: string;
	abstract_text: string;
	author_name: string;
	volume: number | null;
	number: number | null;
	year: number | null;
	published_on: string | null;
}

export interface PublicJournal {
	id: string;
	name: string;
	issn: string | null;
	eissn: string | null;
	ojs_url: string | null;
	articles: PublicArticle[];
}
