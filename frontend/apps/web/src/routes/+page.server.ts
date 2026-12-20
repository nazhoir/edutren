import type { PublicPostSummary, PublicWebsite } from "../lib/public";
import {
	getHostSite,
	getNeedsSetup,
	getPosts,
	getWebsite,
	getWebsiteForHost,
	requestHost,
} from "../lib/server/public-api";

// `/` di domain lembaga (Host terikat ruang kerja) menjadi beranda situs lembaga
// untuk tamu. Di domain utama platform dan bagi pengguna yang sudah masuk,
// halaman tetap landing Edutren / beranda admin (dirender di klien).
export async function load({ request, url, fetch, locals }) {
	if (locals.sessionHint) return { publicSite: null, needsSetup: false };
	const host = requestHost(request, url);
	const [site, needsSetup] = await Promise.all([
		getHostSite(fetch, host),
		getNeedsSetup(fetch),
	]);
	if (!site.workspace_name) return { publicSite: null, needsSetup };
	let website: PublicWebsite | null = null;
	let posts: PublicPostSummary[] = [];
	if (site.public_modules.includes("website")) {
		try {
			const { slug } = await getWebsiteForHost(fetch, host);
			[website, posts] = await Promise.all([
				getWebsite(fetch, slug),
				getPosts(fetch, slug),
			]);
		} catch {
			// Situs belum LIVE: beranda tetap tampil dengan menu layanan.
		}
	}
	return {
		publicSite: { site, website, posts: posts.slice(0, 3) },
		needsSetup,
	};
}
