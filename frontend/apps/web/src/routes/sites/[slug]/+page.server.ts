import { getPosts, getWebsite } from "../../../lib/server/public-api";

export async function load({ params, fetch }) {
	const [site, posts] = await Promise.all([
		getWebsite(fetch, params.slug),
		getPosts(fetch, params.slug),
	]);
	return { site, posts };
}
