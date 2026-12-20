// Sinyal lintas komponen bahwa server menolak karena modul tidak aktif
// (`MODULE_NOT_ENABLED`): modul baru saja dinonaktifkan admin lain, atau menu
// lokal sudah basi. Layout akar mendengarkan dan menyegarkan sesi (`/auth/me`)
// supaya menu dan gerbang modul ikut berubah tanpa memuat ulang halaman.
// Lewat event DOM agar adapter data tidak perlu mengimpor store sesi.

export const MODULE_NOT_ENABLED_EVENT = "edutren:module-not-enabled";

export function signalApiError(code: string | undefined | null): void {
	if (code !== "MODULE_NOT_ENABLED" || typeof window === "undefined") return;
	window.dispatchEvent(new CustomEvent(MODULE_NOT_ENABLED_EVENT));
}
