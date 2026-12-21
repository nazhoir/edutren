import { redirect } from "@sveltejs/kit";

// There is no module index page; the module catalog lives at `/apps`.
export function load() {
	redirect(308, "/apps");
}
