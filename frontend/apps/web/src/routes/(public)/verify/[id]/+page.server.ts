import { error } from "@sveltejs/kit";
import { getVerify } from "../../../../lib/server/public-api";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// This route is printed on the QR codes of signed documents (`PUBLIC_APP_URL/verify/{id}`);
// do not change it.
export async function load({ params, url, fetch }) {
	if (!UUID.test(params.id)) error(404, "Dokumen tidak ditemukan");
	const doc = await getVerify(fetch, params.id);
	// Optional `?sha256=` from old QR codes: match it against the content hash or the PDF hash.
	const claimed = url.searchParams.get("sha256")?.trim().toLowerCase() || null;
	const claimMatches =
		claimed === null
			? null
			: claimed === doc.sha256_hex || claimed === doc.pdf_sha256;
	return { doc, claimed, claimMatches };
}
