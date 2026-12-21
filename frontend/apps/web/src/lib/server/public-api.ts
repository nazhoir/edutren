import { error } from "@sveltejs/kit";
import {
	type CardVerifyResult,
	EMPTY_HOST_SITE,
	type HostSite,
	type PublicJournal,
	type PublicPostDetail,
	type PublicPostSummary,
	type PublicWebsite,
	type RepositoryItem,
	type VerifyResult,
} from "../public";

const apiBase = (
	process.env.PUBLIC_API_BASE_URL_INTERNAL ??
	process.env.PUBLIC_API_BASE_URL ??
	"http://127.0.0.1:8080/api/v1"
).replace(/\/$/, "");

async function publicGet<T>(fetcher: typeof fetch, path: string): Promise<T> {
	const response = await fetcher(`${apiBase}${path}`);
	if (response.status === 404) {
		throw error(404, "Halaman tidak ditemukan");
	}
	if (!response.ok) {
		throw error(502, "Layanan publik sedang tidak tersedia");
	}
	const payload = (await response.json()) as { data: T };
	return payload.data;
}

export function getWebsite(fetcher: typeof fetch, slug: string) {
	return publicGet<PublicWebsite>(
		fetcher,
		`/public/websites/${encodeURIComponent(slug)}`,
	);
}

export function getPosts(fetcher: typeof fetch, slug: string) {
	return publicGet<PublicPostSummary[]>(
		fetcher,
		`/public/websites/${encodeURIComponent(slug)}/posts`,
	);
}

export function getPost(fetcher: typeof fetch, slug: string, post: string) {
	return publicGet<PublicPostDetail>(
		fetcher,
		`/public/websites/${encodeURIComponent(slug)}/posts/${encodeURIComponent(post)}`,
	);
}

/**
 * The hostname the visitor opened. The adapter-node `ORIGIN` makes `url.host`
 * always the main domain, so read the proxy/tunnel header first. Only
 * used to pick public content; authorization still comes from the token in the API.
 */
export function requestHost(request: Request, url: URL): string {
	const raw =
		request.headers.get("x-forwarded-host")?.split(",")[0] ??
		request.headers.get("host") ??
		url.host;
	return raw.trim().toLowerCase().replace(/:\d+$/, "");
}

/** The workspace and public modules owned by the Host; empty when the Host is not bound. */
export async function getHostSite(
	fetcher: typeof fetch,
	host: string,
): Promise<HostSite> {
	try {
		const response = await fetcher(
			`${apiBase}/public/host-context?host=${encodeURIComponent(host)}`,
		);
		if (!response.ok) return EMPTY_HOST_SITE;
		const payload = (await response.json()) as { data?: Partial<HostSite> };
		return { ...EMPTY_HOST_SITE, ...payload.data };
	} catch {
		return EMPTY_HOST_SITE;
	}
}

/**
 * Whether the installation still needs a first admin (F-24). The initial setup link
 * on the guest home page only shows when it is really needed; when the status
 * cannot be read, it is treated as not needed so the link does not get in the way.
 */
export async function getNeedsSetup(fetcher: typeof fetch): Promise<boolean> {
	try {
		const response = await fetcher(`${apiBase}/setup`);
		if (!response.ok) return false;
		const payload = (await response.json()) as {
			data?: { needs_setup?: boolean };
		};
		return payload.data?.needs_setup === true;
	} catch {
		return false;
	}
}

export function getWebsiteForHost(fetcher: typeof fetch, host: string) {
	return publicGet<{ slug: string; name: string }>(
		fetcher,
		`/public/websites?host=${encodeURIComponent(host)}`,
	);
}

export function getVerify(fetcher: typeof fetch, id: string) {
	return publicGet<VerifyResult>(
		fetcher,
		`/public/verify/${encodeURIComponent(id)}`,
	);
}

export function getVerifyByToken(fetcher: typeof fetch, token: string) {
	return publicGet<VerifyResult>(
		fetcher,
		`/public/verify/token/${encodeURIComponent(token)}`,
	);
}

export function getCardVerify(fetcher: typeof fetch, token: string) {
	return publicGet<CardVerifyResult>(
		fetcher,
		`/public/id-cards/verify/${encodeURIComponent(token)}`,
	);
}

export function getRepositoryItems(
	fetcher: typeof fetch,
	host: string,
	q: string,
) {
	const query = new URLSearchParams({ host });
	if (q) query.set("q", q);
	return publicGet<RepositoryItem[]>(
		fetcher,
		`/public/repository/items?${query}`,
	);
}

export function getJournals(fetcher: typeof fetch, host: string) {
	return publicGet<PublicJournal[]>(
		fetcher,
		`/public/journals?host=${encodeURIComponent(host)}`,
	);
}
