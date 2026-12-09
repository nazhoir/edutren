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

/** Block CMS bebas bentuk; ambil teks yang bisa ditampilkan tanpa HTML mentah. */
export function blockText(content: Record<string, unknown>): string {
	for (const key of ["text", "body", "value", "content"]) {
		const value = content[key];
		if (typeof value === "string" && value.trim()) {
			return value;
		}
	}
	// HTML CMS dirender sebagai teks agar tidak membuka jalur XSS di situs publik.
	if (typeof content.html === "string") {
		return content.html
			.replace(/<[^>]*>/g, " ")
			.replace(/\s+/g, " ")
			.trim();
	}
	return "";
}
