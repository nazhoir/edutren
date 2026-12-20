import { error } from "@sveltejs/kit";

export async function load({ parent }) {
	const { site } = await parent();
	if (!site.admission_institution_id) {
		error(404, "Pendaftaran peserta didik baru belum dibuka di domain ini");
	}
	return { institutionId: site.admission_institution_id };
}
