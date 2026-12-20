import type { LayoutServerLoad } from "./$types";

// Petunjuk sesi per permintaan (cookie ada/tidak) supaya render pertama tidak
// berkedip ke beranda tamu bagi pengguna yang sudah masuk. Tidak bergantung pada
// `url`, jadi tidak dimuat ulang pada setiap navigasi klien.
export const load: LayoutServerLoad = ({ locals }) => ({
	sessionHint: locals.sessionHint,
});
