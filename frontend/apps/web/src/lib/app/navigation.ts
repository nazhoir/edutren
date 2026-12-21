// Client-side auth navigation. Separate from `routes.ts` (pure, tested with `bun test`)
// because it depends on `$app/navigation`.
import { goto } from "$app/navigation";
import { loginHref } from "./routes";

/** Go to `/login` with `next` = the current page, so we come back here after signing in. */
export function gotoLogin() {
	return goto(loginHref(window.location.pathname, window.location.search), {
		replaceState: true,
	});
}
