import type { PublicPostSummary, PublicWebsite } from "../lib/public";
import {
	getHostSite,
	getNeedsSetup,
	getPosts,
	getWebsite,
	getWebsiteForHost,
	requestHost,
} from "../lib/server/public-api";

// `/` on an institution domain (Host bound to a workspace) becomes the institution site home
// for guests. On the platform's main domain and for signed-in users,
// the page stays the Edutren landing page / admin home (rendered on the client).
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
			// The site is not LIVE yet: the home page still shows with the services menu.
		}
	}
	return {
		publicSite: { site, website, posts: posts.slice(0, 3) },
		needsSetup,
	};
}
