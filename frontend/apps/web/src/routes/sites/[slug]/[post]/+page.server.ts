import { getPost } from "../../../../lib/server/public-api";

export async function load({ params, fetch }) {
	const post = await getPost(fetch, params.slug, params.post);
	return { post, siteSlug: params.slug };
}
