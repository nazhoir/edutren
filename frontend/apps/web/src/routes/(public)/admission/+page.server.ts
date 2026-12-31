import { getAdmission, requestHost } from "../../../lib/server/public-api";

export async function load({ fetch, request, url }) {
	return getAdmission(
		fetch,
		requestHost(request, url),
		url.searchParams.get("institution"),
	);
}
