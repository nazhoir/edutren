import { error } from "@sveltejs/kit";

// Self-registration only opens on institution domains that have the `students`
// module enabled (the same requirement as `POST /auth/ppdb-register`).
export async function load({ parent }) {
	const { site } = await parent();
	if (!site.admission_institution_id) {
		error(404, "Pendaftaran peserta didik baru belum dibuka di domain ini");
	}
	return {};
}
