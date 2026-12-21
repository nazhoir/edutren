import { error } from "@sveltejs/kit";
import { getPosts, getWebsiteForHost } from "../../../lib/server/public-api";

// News of the Host's institution site; only when the `website` module is active.
export async function load({ parent, fetch }) {
	const { host, site } = await parent();
	if (!site.public_modules.includes("website")) {
		error(404, "Berita belum tersedia di domain ini");
	}
	const website = await getWebsiteForHost(fetch, host);
	const posts = await getPosts(fetch, website.slug);
	return { website, posts };
}
