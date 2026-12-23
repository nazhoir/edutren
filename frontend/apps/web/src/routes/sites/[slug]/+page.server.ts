import { getPosts } from "../../../lib/server/public-api";

export async function load({ params, fetch }) {
	return { posts: await getPosts(fetch, params.slug) };
}
