import { error } from "@sveltejs/kit";
import { getPost, getWebsiteForHost } from "../../../../lib/server/public-api";

export async function load({ parent, params, fetch }) {
	const { host, site } = await parent();
	if (!site.public_modules.includes("website")) {
		error(404, "Berita belum tersedia di domain ini");
	}
	const website = await getWebsiteForHost(fetch, host);
	return { website, post: await getPost(fetch, website.slug, params.slug) };
}
