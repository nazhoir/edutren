// Page frame rules: the admin sidebar is used when signed in **and** there is
// an active workspace; the `/onboarding` wizard shows full-screen while there are no modules,
// while other pages keep the frame so the catalog/users menus stay reachable.
import { describe, expect, test } from "bun:test";

import {
	hasOwnShell,
	isProtectedPath,
	shellAllowsView,
	usesAdminShell,
} from "./shell";

const state = (overrides: Partial<Parameters<typeof usesAdminShell>[0]>) => ({
	path: "/",
	authenticated: true,
	hasActiveContext: true,
	enabledModules: [] as string[],
	...overrides,
});

describe("kerangka halaman (sidebar)", () => {
	test("tahap setup tanpa ruang kerja tampil penuh", () => {
		for (const path of ["/setup/workspace", "/apps", "/", "/users"]) {
			expect(usesAdminShell(state({ path, hasActiveContext: false }))).toBe(
				false,
			);
		}
	});

	test("ruang kerja aktif tanpa modul tetap berkerangka agar menu terjangkau", () => {
		for (const path of ["/apps", "/", "/users", "/settings"]) {
			expect(usesAdminShell(state({ path }))).toBe(true);
		}
	});

	test("wizard /setup/workspace tampil penuh selama belum ada modul", () => {
		expect(usesAdminShell(state({ path: "/setup/workspace" }))).toBe(false);
		expect(
			usesAdminShell(
				state({ path: "/setup/workspace", enabledModules: ["students"] }),
			),
		).toBe(true);
		// K-53 P2-3: `/onboarding` (profil & unit) selalu berkerangka.
		expect(usesAdminShell(state({ path: "/onboarding" }))).toBe(true);
		expect(
			usesAdminShell(
				state({ path: "/modules/academic", enabledModules: ["academic"] }),
			),
		).toBe(true);
	});

	test("belum masuk tidak pernah memakai sidebar", () => {
		expect(
			usesAdminShell(
				state({
					path: "/",
					authenticated: false,
					enabledModules: ["students"],
				}),
			),
		).toBe(false);
	});

	test("halaman berkerangka sendiri tetap penuh walau ada modul aktif", () => {
		for (const path of [
			"/setup",
			"/login",
			"/news/berita",
			"/sites/contoh",
			"/teacher/my-attendance",
			"/modules/letters/editor",
		]) {
			expect(hasOwnShell(path)).toBe(true);
			expect(
				usesAdminShell(state({ path, enabledModules: ["academic"] })),
			).toBe(false);
		}
	});

	test("halaman terproteksi menunggu sesi sebelum dirender", () => {
		expect(isProtectedPath("/modules/academic")).toBe(true);
		expect(isProtectedPath("/modules")).toBe(true);
		expect(isProtectedPath("/setup")).toBe(false);
		expect(shellAllowsView("/modules/academic", false)).toBe(false);
		expect(shellAllowsView("/modules/academic", true)).toBe(true);
		expect(shellAllowsView("/login", false)).toBe(true);
	});
});
