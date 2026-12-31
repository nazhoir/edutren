import { describe, expect, test } from "bun:test";
import { isActiveNav, isPublicPage, publicNav } from "./publicNav";
import { routeAccess } from "./routes";
import { hasOwnShell } from "./shell";

describe("menu situs publik", () => {
	test("tanpa modul publik hanya beranda dan verifikasi", () => {
		expect(publicNav([]).map((item) => item.href)).toEqual(["/", "/verify"]);
	});

	test("item mengikuti modul aktif pada Host", () => {
		const hrefs = publicNav(["website", "journal"]).map((item) => item.href);
		expect(hrefs).toEqual(["/", "/news", "/journals", "/verify"]);
		expect(hrefs).not.toContain("/admission");
		expect(hrefs).not.toContain("/repository");
	});

	test("situs Yayasan menampilkan pendaftaran bila salah satu lembaganya menerima", () => {
		const hrefs = publicNav([], true).map((item) => item.href);
		expect(hrefs).toEqual(["/", "/admission", "/verify"]);
	});

	test("item aktif: beranda persis, lainnya awalan", () => {
		expect(isActiveNav("/", "/news")).toBe(false);
		expect(isActiveNav("/news", "/news/judul")).toBe(true);
		expect(isActiveNav("/news", "/newsletter")).toBe(false);
	});

	test("halaman publik punya shell sendiri dan bisa diakses tamu", () => {
		for (const path of [
			"/news",
			"/news/a",
			"/admission",
			"/repository",
			"/journals",
			"/verify/x",
		]) {
			expect(isPublicPage(path)).toBe(true);
			expect(hasOwnShell(path)).toBe(true);
			expect(routeAccess(path)).toBe("public");
		}
		// PPDB status uses the site shell but requires login.
		expect(hasOwnShell("/admission/status")).toBe(true);
		expect(routeAccess("/admission/status")).toBe("protected");
		expect(routeAccess("/admission/register")).toBe("guest");
		expect(isPublicPage("/public")).toBe(false);
		expect(hasOwnShell("/public")).toBe(false);
	});
});
