import { redirect } from "@sveltejs/kit";

// Alamat lama `/onboarding/selesai`; halaman kini `/onboarding/complete`.
export function load() {
	redirect(308, "/onboarding/complete");
}
