import { getWebsite } from "../../../lib/server/public-api";

export async function load({ params, fetch }) {
	return { site: await getWebsite(fetch, params.slug) };
}
