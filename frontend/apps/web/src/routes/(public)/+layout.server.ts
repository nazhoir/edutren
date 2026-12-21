import { getHostSite, requestHost } from "../../lib/server/public-api";

// The Host's workspace and its public modules; used by the site menu and
// pages that only show when their module is active.
export async function load({ request, url, fetch }) {
	const host = requestHost(request, url);
	return { host, site: await getHostSite(fetch, host) };
}
