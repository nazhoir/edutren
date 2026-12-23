import { getHostSite, requestHost } from "../../lib/server/public-api";
import { webManifest } from "../../lib/server/web-manifest";
import type { RequestHandler } from "./$types";

export const GET: RequestHandler = async ({ fetch, request, url }) => {
	const { brand } = await getHostSite(fetch, requestHost(request, url));
	return new Response(JSON.stringify(webManifest(brand)), {
		headers: {
			"content-type": "application/manifest+json",
			"cache-control": "private, max-age=300",
		},
	});
};
