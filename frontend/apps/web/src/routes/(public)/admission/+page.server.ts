import { error } from "@sveltejs/kit";

// Pendaftaran mandiri hanya dibuka di domain lembaga yang mengaktifkan modul
// `students` (sama dengan syarat `POST /auth/ppdb-register`).
export async function load({ parent }) {
	const { site } = await parent();
	if (!site.admission_institution_id) {
		error(404, "Pendaftaran peserta didik baru belum dibuka di domain ini");
	}
	return {};
}
