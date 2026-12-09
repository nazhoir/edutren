import type { Handle } from "@sveltejs/kit/hooks";

// Header keamanan untuk semua respons web; CSP dipasang SvelteKit lewat
// opsi `csp` di vite.config.ts.
export const handle: Handle = async ({ event, resolve }) => {
	const response = await resolve(event);
	response.headers.set("x-content-type-options", "nosniff");
	response.headers.set("referrer-policy", "no-referrer");
	response.headers.set("x-frame-options", "DENY");
	return response;
};
