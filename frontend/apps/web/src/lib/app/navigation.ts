// Navigasi auth di klien. Dipisah dari `routes.ts` (murni, diuji `bun test`)
// karena bergantung pada `$app/navigation`.
import { goto } from "$app/navigation";
import { loginHref } from "./routes";

/** Ke `/login` dengan `next` = halaman saat ini, supaya kembali ke sini setelah masuk. */
export function gotoLogin() {
	return goto(loginHref(window.location.pathname, window.location.search), {
		replaceState: true,
	});
}
