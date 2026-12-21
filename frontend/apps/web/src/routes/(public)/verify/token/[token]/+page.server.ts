import { error } from "@sveltejs/kit";
import { getVerifyByToken } from "../../../../../lib/server/public-api";

const TOKEN_RE = /^[a-zA-Z0-9_-]{16,64}$/;

export async function load({ params, fetch }) {
	if (!TOKEN_RE.test(params.token)) error(404, "Dokumen tidak ditemukan");
	const doc = await getVerifyByToken(fetch, params.token);
	return { doc, token: params.token };
}
