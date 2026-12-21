import type { LayoutServerLoad } from "./$types";

// Per-request session hint (cookie present or not) so the first render does not
// flicker to the guest home for signed-in users. Does not depend on
// `url`, so it is not reloaded on every client navigation.
export const load: LayoutServerLoad = ({ locals }) => ({
	sessionHint: locals.sessionHint,
});
