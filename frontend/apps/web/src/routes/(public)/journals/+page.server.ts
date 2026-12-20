import { error } from "@sveltejs/kit";
import { getJournals } from "../../../lib/server/public-api";

export async function load({ parent, fetch }) {
	const { host, site } = await parent();
	if (!site.public_modules.includes("journal")) {
		error(404, "Jurnal belum tersedia di domain ini");
	}
	return { journals: await getJournals(fetch, host) };
}
