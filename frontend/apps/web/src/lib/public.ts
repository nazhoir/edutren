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

/** Host context for public pages (`GET /public/host-context`). */
export interface HostSite {
	workspace_name: string | null;
	/** Active modules that have a public page in the Host's workspace. */
	public_modules: string[];
	/** Target institution for PPDB/PMB registration; null when not open. */
	admission_institution_id: string | null;
	brand: { display_name: string; primary_color: string } | null;
}

export const EMPTY_HOST_SITE: HostSite = {
	workspace_name: null,
	public_modules: [],
	admission_institution_id: null,
	brand: null,
};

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
