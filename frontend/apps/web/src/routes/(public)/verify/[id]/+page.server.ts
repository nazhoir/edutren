import { error } from "@sveltejs/kit";
import { getVerify } from "../../../../lib/server/public-api";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

// Rute ini tercetak di QR dokumen bertanda tangan (`PUBLIC_APP_URL/verify/{id}`);
// jangan diubah.
export async function load({ params, url, fetch }) {
	if (!UUID.test(params.id)) error(404, "Dokumen tidak ditemukan");
	const doc = await getVerify(fetch, params.id);
	// `?sha256=` opsional dari QR lama: cocokkan dengan hash isi atau hash PDF.
	const claimed = url.searchParams.get("sha256")?.trim().toLowerCase() || null;
	const claimMatches =
		claimed === null
			? null
			: claimed === doc.sha256_hex || claimed === doc.pdf_sha256;
	return { doc, claimed, claimMatches };
}
