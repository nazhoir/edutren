import { getHostSite, requestHost } from "../../lib/server/public-api";
import { touchIconUrl } from "../../lib/server/web-manifest";
import type { RequestHandler } from "./$types";

export const GET: RequestHandler = async ({ fetch, request, url }) => {
	const { brand } = await getHostSite(fetch, requestHost(request, url));
	return new Response(null, {
		status: 302,
		headers: {
			location: touchIconUrl(brand),
			"cache-control": "private, max-age=300",
		},
	});
};
