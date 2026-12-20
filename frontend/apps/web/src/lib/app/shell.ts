// Aturan kerangka halaman: kapan memakai `LiveShell` (sidebar admin) dan kapan
// halaman tampil penuh. Dipisah dari `+layout.svelte` agar dapat diuji tanpa DOM.
//
// Dua kesalahan yang dijaga di sini:
// - Sidebar muncul pada tahap setup (belum ada ruang kerja) — dulu semua halaman
//   terautentikasi memakai sidebar.
// - Sidebar hilang setelah ruang kerja dibuat tetapi belum ada modul aktif —
//   akibatnya tidak ada satu pun menu (katalog, pengguna, pengaturan) yang bisa
//   dituju tanpa mengetik URL. Ruang kerja yang sudah dipilih selalu berkerangka;
//   hanya wizard `/setup/workspace` yang tampil penuh selama modul masih kosong.

import { isPublicPage } from "./publicNav";
import { routeAccess } from "./routes";

/**
 * Halaman yang wajib punya sesi. Deny-by-default: semua path selain daftar publik
 * dan khusus-tamu di `routes.ts` (`ROUTE_RULES`) dianggap terproteksi.
 */
export function isProtectedPath(path: string): boolean {
	return routeAccess(path) === "protected";
}

/** Area yang memakai layout khusus sendiri (tanpa LiveShell admin). */
export function hasOwnShell(path: string): boolean {
	return (
		path === "/login" ||
		path === "/activate" ||
		path === "/setup" ||
		isPublicPage(path) ||
		path.startsWith("/sites/") ||
		path === "/teacher" ||
		path.startsWith("/teacher/") ||
		path === "/student" ||
		path.startsWith("/student/") ||
		path === "/guardian" ||
		path.startsWith("/guardian/")
	);
}

export interface ShellState {
	path: string;
	authenticated: boolean;
	/** Ruang kerja (Yayasan/Lembaga) sudah dipilih; `false` pada tahap setup awal. */
	hasActiveContext: boolean;
	/** Modul aktif pada ruang kerja ini (`session.enabledModules`). */
	enabledModules: readonly string[];
}

/**
 * Sidebar admin dipakai bila sudah masuk **dan** sudah punya ruang kerja aktif.
 * Wizard `/onboarding` tetap tampil penuh selama belum ada modul aktif, supaya
 * tahap setup tidak berkerangka setengah jadi.
 */
export function usesAdminShell({
	path,
	authenticated,
	hasActiveContext,
	enabledModules,
}: ShellState): boolean {
	if (!authenticated) return false;
	if (hasOwnShell(path)) return false;
	if (!hasActiveContext) return false;
	// K-53 P2-3: wizard buat ruang kerja pertama dipisah ke `/setup/workspace`;
	// `/onboarding` kini murni halaman profil & unit yang selalu berkerangka.
	if (path === "/setup/workspace" && enabledModules.length === 0) return false;
	return true;
}

/** Halaman boleh dirender: publik, sudah masuk, atau hidrasi sesi belum selesai. */
export function shellAllowsView(path: string, hasSession: boolean): boolean {
	return !isProtectedPath(path) || hasSession;
}
