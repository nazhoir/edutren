import { error } from "@sveltejs/kit";
import { getCardVerify } from "../../../../../lib/server/public-api";

const TOKEN_RE = /^[a-zA-Z0-9_-]{16,64}$/;

export async function load({ params, fetch }) {
	if (!TOKEN_RE.test(params.token)) error(404, "Kartu identitas tidak ditemukan");
	const card = await getCardVerify(fetch, params.token);
	return { card };
}
