import { error } from "@sveltejs/kit";
import { getRepositoryItems } from "../../../lib/server/public-api";

export async function load({ parent, url, fetch }) {
	const { host, site } = await parent();
	if (!site.public_modules.includes("repository")) {
		error(404, "Repositori belum tersedia di domain ini");
	}
	const q = (url.searchParams.get("q") ?? "").trim().slice(0, 100);
	return { q, items: await getRepositoryItems(fetch, host, q) };
}
