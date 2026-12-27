// A cross-component signal that the server rejected because a module is not active
// (`MODULE_NOT_ENABLED`): the module was just disabled by another admin, or the local
// menu is stale. The root layout listens and refreshes the session (`/auth/me`)
// so menus and module gates change too without reloading the page.
// Through a DOM event so the data adapter does not need to import the session store.

export const MODULE_NOT_ENABLED_EVENT = "edutren:module-not-enabled";

export function signalApiError(code: string | undefined | null): void {
	if (code !== "MODULE_NOT_ENABLED" || typeof window === "undefined") return;
	window.dispatchEvent(new CustomEvent(MODULE_NOT_ENABLED_EVENT));
}
