import { redirect } from "@sveltejs/kit";

// The old address `/onboarding/selesai`; the page is now `/onboarding/complete`.
export function load() {
	redirect(308, "/onboarding/complete");
}
