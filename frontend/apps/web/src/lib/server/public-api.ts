import { error } from "@sveltejs/kit";
import type {
	PublicPostDetail,
	PublicPostSummary,
	PublicWebsite,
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

