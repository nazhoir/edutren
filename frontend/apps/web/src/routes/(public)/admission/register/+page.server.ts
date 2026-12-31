import { redirect } from "@sveltejs/kit";
import { getAdmission, requestHost } from "../../../../lib/server/public-api";

// The account belongs to one institution, so that choice comes first; without an open wave there
// is no form to fill in yet.
export async function load({ fetch, request, url }) {
	const chosen = url.searchParams.get("institution");
	const { institution } = await getAdmission(
		fetch,
		requestHost(request, url),
		chosen,
	);
	if (!institution) redirect(303, "/admission");
	if (institution.waves.length === 0)
		redirect(
			303,
			`/admission?institution=${encodeURIComponent(institution.code)}`,
		);
	return { institution };
}
