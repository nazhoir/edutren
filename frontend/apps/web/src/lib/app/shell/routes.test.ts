// Page access classes + destination after signing in (Phase 1 of the navigation/auth audit).
import { describe, expect, test } from "bun:test";

import { ROLES } from "../../shared/core/permissions";
import {
	areaFor,
	bypassGuestRedirect,
	homeFor,
	landingAfterAuth,
	loginHref,
	nextAllowedFor,
	redirectFor,
	routeAccess,
	safeNext,
} from "./routes";

const ctx = (scope_type: string, role_code: string) => ({
	scope_type,
	role_code,
});

describe("kelas akses halaman", () => {
	test("halaman publik dapat dibuka tanpa login", () => {
		for (const path of [
			"/",
			"/sites/al-hikmah",
			"/sites/al-hikmah/berita-1",
			"/verify/0190f5c2-0000-7000-8000-000000000000",
			"/admission",
			"/news",
			"/news/pengumuman",
			"/repository",
			"/journals",
			"/api/v1/auth/me",
			"/favicon.png",
		]) {
			expect(routeAccess(path)).toBe("public");
		}
	});

	test("halaman khusus tamu", () => {
		for (const path of [
			"/login",
			"/activate",
			"/forgot-password",
			"/reset-password/rst_abc",
			"/setup",
			"/admission/register",
		]) {
			expect(routeAccess(path)).toBe("guest");
		}
	});

	test("deny-by-default: halaman lain terproteksi", () => {
		for (const path of [
			"/apps",
			"/modules/academic",
			"/mobile",
			"/teacher",
			"/student/schedule",
			"/guardian",
			"/sso/authorize",
			"/admission/status",
			"/setup/workspace",
			"/halaman-baru-yang-belum-terdaftar",
			// A similar prefix is not public.
			"/newsletter",
			"/verifyx",
			"/loginx",
		]) {
			expect(routeAccess(path)).toBe("protected");
		}
	});
});

describe("area kerja dan beranda", () => {
	test("konteks portal punya beranda sendiri", () => {
		expect(homeFor(ctx("STUDENT", "STUDENT"))).toBe("/student");
		expect(homeFor(ctx("GUARDIAN", "GUARDIAN"))).toBe("/guardian");
		expect(homeFor(ctx("INSTITUTION", "TEACHER"))).toBe("/teacher");
		expect(homeFor(ctx("INSTITUTION", "guru"))).toBe("/teacher");
		expect(homeFor(ctx("INSTITUTION", "PPDB_APPLICANT"))).toBe(
			"/admission/status",
		);
	});

	test("staf dan tanpa konteks ke beranda admin", () => {
		expect(homeFor(ctx("INSTITUTION", "ADMIN"))).toBe("/");
		expect(homeFor(ctx("FOUNDATION", "FOUNDATION_ADMIN"))).toBe("/");
		expect(homeFor(null)).toBe("/");
		expect(areaFor(ctx("INSTITUTION", "TREASURER"))).toBe("admin");
	});
});

describe("next yang aman", () => {
	test("menerima path relatif origin sama", () => {
		expect(safeNext("/apps")).toBe("/apps");
		expect(safeNext("/sso/authorize?client_id=a&state=b")).toBe(
			"/sso/authorize?client_id=a&state=b",
		);
		expect(safeNext("/modules/academic#nilai")).toBe("/modules/academic#nilai");
	});

	test("menolak open redirect dan putaran ke halaman tamu", () => {
		for (const raw of [
			null,
			"",
			"apps",
			"//evil.example",
			"/\\evil.example",
			"/%5Cevil",
			"https://evil.example/apps",
			"javascript:alert(1)",
			"/apps\n",
			"/login",
			"/login?next=/apps",
			"/activate?token=x",
		]) {
			const value = safeNext(raw);
			if (raw === "/%5Cevil") {
				// An encoded backslash is still a regular path on the same origin.
				expect(value).toBe("/%5Cevil");
			} else {
				expect(value).toBeNull();
			}
		}
	});

	test("next dibatasi area konteks", () => {
		const student = ctx("STUDENT", "STUDENT");
		expect(nextAllowedFor("/student/schedule", student)).toBe(true);
		expect(nextAllowedFor("/apps", student)).toBe(false);
		expect(nextAllowedFor("/teacher", student)).toBe(false);
		expect(nextAllowedFor("/profile", student)).toBe(true);
		expect(nextAllowedFor("/sites/al-hikmah", student)).toBe(true);
		const admin = ctx("INSTITUTION", "ADMIN");
		expect(nextAllowedFor("/apps", admin)).toBe(true);
		expect(nextAllowedFor("/teacher", admin)).toBe(false);
		expect(nextAllowedFor("/guardian", admin)).toBe(false);
		const applicant = ctx("INSTITUTION", "PPDB_APPLICANT");
		expect(nextAllowedFor("/apps", applicant)).toBe(false);
		expect(nextAllowedFor("/admission/status", applicant)).toBe(true);
	});
});

describe("area toko dan ruang pengajar (K-81)", () => {
	const cashier = ctx("INSTITUTION", "CASHIER");
	const staff = ctx("INSTITUTION", "STAFF");
	const teacher = ctx("INSTITUTION", "TEACHER");
	const custom = (...permissions: string[]) => ({
		...ctx("INSTITUTION", "PERAN_BARU"),
		permissions,
	});

	test("pegawai toko mendarat di toko dan hanya membuka layar toko", () => {
		for (const role of ["CASHIER", "KASIR", "STORE_MANAGER"])
			expect(homeFor(ctx("INSTITUTION", role)), role).toBe("/store");
		for (const path of [
			"/store",
			"/modules/pos/cashier",
			"/modules/parent_shop",
			"/staff/leave",
			"/profile",
			"/notifications",
		])
			expect(nextAllowedFor(path, cashier), path).toBe(true);
		for (const path of [
			"/teacher",
			"/reports",
			"/users",
			"/modules/academic",
			"/modules/position",
		])
			expect(nextAllowedFor(path, cashier), path).toBe(false);
		expect(landingAfterAuth({ next: "/reports", active: cashier })).toBe(
			"/store",
		);
	});

	test("peran buatan sendiri yang hanya mengurus toko ikut area toko", () => {
		expect(areaFor(custom("STORE_SELL", "SELF_SERVICE"))).toBe("store");
		expect(areaFor(custom("STORE_SELL", "FINANCE_READ"))).toBe("admin");
		expect(areaFor(custom("SELF_SERVICE"))).toBe("admin");
		expect(areaFor(custom())).toBe("admin");
	});

	test("ruang pengajar hanya untuk guru", () => {
		expect(nextAllowedFor("/teacher/schedule", teacher)).toBe(true);
		for (const role of ROLES)
			expect(
				nextAllowedFor("/teacher", {
					...ctx("INSTITUTION", role.code),
					permissions: role.grants,
				}),
				role.code,
			).toBe(role.code === "TEACHER");
		const honorary = custom("ACADEMIC_READ", "TEACHING_WRITE", "SELF_SERVICE");
		expect(nextAllowedFor("/teacher", honorary)).toBe(true);
		expect(
			nextAllowedFor("/teacher", custom("TEACHING_WRITE", "FINANCE_READ")),
		).toBe(false);
	});

	test("halaman toko tertutup bagi peran lain", () => {
		expect(nextAllowedFor("/store", staff)).toBe(false);
		expect(nextAllowedFor("/store", teacher)).toBe(false);
	});

	test("tautan lama ke layanan pribadi tetap sampai ke halamannya", () => {
		expect(redirectFor("/teacher/leave", cashier)).toBe("/staff/leave");
		expect(redirectFor("/teacher/letters", staff)).toBe("/staff/letters");
		expect(redirectFor("/staff/letters", teacher)).toBe("/teacher/letters");
		expect(redirectFor("/teacher/schedule", staff)).toBe("/");
		expect(redirectFor("/teacher/leave", ctx("STUDENT", "STUDENT"))).toBe(
			"/student",
		);
	});
});

describe("tujuan setelah masuk", () => {
	test("next yang sah dipakai", () => {
		expect(
			landingAfterAuth({
				next: "/apps",
				active: ctx("INSTITUTION", "ADMIN"),
				availableCount: 1,
			}),
		).toBe("/apps");
	});

	test("next di luar area jatuh ke beranda area", () => {
		expect(
			landingAfterAuth({
				next: "/apps",
				active: ctx("GUARDIAN", "GUARDIAN"),
				availableCount: 1,
			}),
		).toBe("/guardian");
		expect(
			landingAfterAuth({
				next: "//evil.example",
				active: ctx("INSTITUTION", "TEACHER"),
			}),
		).toBe("/teacher");
	});

	test("tanpa ruang kerja ke wizard /setup/workspace", () => {
		expect(landingAfterAuth({ active: null, availableCount: 0 })).toBe(
			"/setup/workspace",
		);
		expect(landingAfterAuth({ active: null, availableCount: 2 })).toBe("/");
	});

	test("tautan login membawa halaman asal", () => {
		expect(loginHref("/modules/academic", "?tab=nilai")).toBe(
			`/login?next=${encodeURIComponent("/modules/academic?tab=nilai")}`,
		);
		expect(loginHref("/")).toBe("/login");
		expect(loginHref("/login")).toBe("/login");
	});

	test("tiket SSO dan tautan aktivasi tidak dialihkan", () => {
		expect(bypassGuestRedirect(new URL("http://x/login?ticket=abc"))).toBe(
			true,
		);
		expect(bypassGuestRedirect(new URL("http://x/activate?token=abc"))).toBe(
			true,
		);
		expect(bypassGuestRedirect(new URL("http://x/login?next=/apps"))).toBe(
			false,
		);
		expect(bypassGuestRedirect(new URL("http://x/activate"))).toBe(false);
		// A signed-in user can still ask for, and use, a link for a forgotten password.
		expect(bypassGuestRedirect(new URL("http://x/forgot-password"))).toBe(true);
		expect(bypassGuestRedirect(new URL("http://x/reset-password/a"))).toBe(
			true,
		);
	});
});
