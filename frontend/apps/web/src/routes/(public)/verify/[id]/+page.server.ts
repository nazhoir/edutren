import { error } from "@sveltejs/kit";
import { findVerify, getReceiptVerify } from "../../../../lib/server/public-api";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// This route is printed on the QR codes of signed documents and payment receipts
// (`PUBLIC_APP_URL/verify/{id}`); do not change it.
export async function load({ params, url, fetch }) {
	if (!UUID.test(params.id)) error(404, "Dokumen tidak ditemukan");
	const doc = await findVerify(fetch, params.id);
	if (!doc)
		return {
			receipt: await getReceiptVerify(fetch, params.id),
			doc: null,
			claimed: null,
			claimMatches: null,
		};
	// Optional `?sha256=` from old QR codes: match it against the content hash or the PDF hash.
	const claimed = url.searchParams.get("sha256")?.trim().toLowerCase() || null;
	const claimMatches =
		claimed === null
			? null
			: claimed === doc.sha256_hex || claimed === doc.pdf_sha256;
	return { receipt: null, doc, claimed, claimMatches };
}
