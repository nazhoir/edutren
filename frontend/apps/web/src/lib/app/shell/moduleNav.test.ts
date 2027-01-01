// Navigation audit Phase 2: menu items (admin, teacher, student, guardian) only appear
// when their owning module is active; portal screens have a computable required module.
import { describe, expect, test } from "bun:test";
import { ROLES, roleByCode } from "../../shared/core/permissions";
import { MODULES } from "../../modules/index";
import { managersOnly } from "../adapter";
import { readsRows } from "../data/writeAccess";
import {
	buildGuardianPortalNav,
	buildLiveNav,
	buildStoreNav,
	buildStudentPortalNav,
	buildTeacherNav,
	foundationManagedInContext,
	INSTITUTION_ONLY_MODULES,
	serverMenuAllowed,
	serverModuleLinks,
} from "./liveNav";
import {
	PORTAL_ROUTES,
	portalHref,
	portalLinkAvailable,
	portalTarget,
	requiredModule,
} from "./portalRoutes";
import { buildTeachingNav, teachingScreen } from "./teachingRoom";
import { formatCell } from "../data/serverModuleFormat";
import { viewHref } from "../viewSlugs";

const allHrefs = (
	sections: { links: { href: string; children?: { href: string }[] }[] }[],
) =>
	sections.flatMap((s) =>
		s.links.flatMap((l) => [l.href, ...(l.children ?? []).map((c) => c.href)]),
	);

describe("modul wajib layar portal", () => {
	test("setiap target portal punya modul yang terdaftar di katalog", () => {
		const known = new Set(MODULES.map((m) => m.code));
		for (const [path, target] of Object.entries(PORTAL_ROUTES)) {
			const needed = requiredModule(target);
			if (["notifications", "announcements", "profile"].includes(target.kind)) {
				expect(needed).toBeNull();
				continue;
			}
			expect(needed, path).not.toBeNull();
			expect(known.has(needed as string), `${path} -> ${needed}`).toBe(true);
		}
	});

	test("menu portal dan PORTAL_ROUTES satu sumber (K-53 P2-4)", async () => {
		const fs = await import("node:fs");
		const path = await import("node:path");
		const nav = fs.readFileSync(
			path.join(import.meta.dir, "liveNav.ts"),
			"utf8",
		);
		// Every portal link in the menu goes through `portalHref` (source: PORTAL_ROUTES).
		const navKeys = new Set(
			[
				...nav.matchAll(
					/portalHref\("(\/(?:teacher|student|guardian)\/[a-z-]+)"\)/g,
				),
			].map((m) => m[1]),
		);
		for (const key of navKeys) {
			expect(Object.hasOwn(PORTAL_ROUTES, key), key).toBe(true);
		}
		expect(() => portalHref("/student/tidak-ada")).toThrow();
		expect(portalHref("/student/exams")).toBe("/student/exams");
	});

	test("contoh pemetaan", () => {
		expect(requiredModule(portalTarget("/student/exams"))).toBe("cbt");
		expect(requiredModule(portalTarget("/student/wallet"))).toBe("wallet");
		expect(requiredModule(portalTarget("/guardian/leave-permits"))).toBe(
			"boarding",
		);
		expect(requiredModule(portalTarget("/teacher/leave"))).toBe("time_off");
		expect(requiredModule(portalTarget("/teacher/schedule"))).toBe("academic");
		expect(portalLinkAvailable("/student", [])).toBe(true);
		expect(portalLinkAvailable("/student/notifications", [])).toBe(true);
		expect(portalLinkAvailable("/student/exams", [])).toBe(false);
		expect(portalLinkAvailable("/student/exams", ["cbt"])).toBe(true);
	});
});

describe("menu portal disaring modul aktif", () => {
	test("tanpa modul: hanya beranda dan notifikasi/profil", () => {
		const student = buildStudentPortalNav("FORMAL", []);
		expect([...student.primary, ...student.more].map((i) => i.href)).toEqual([
			"/student",
			"/student/announcements",
		]);
		const guardian = buildGuardianPortalNav("FORMAL", []);
		// Announcements = notifications, always available.
		expect([...guardian.primary, ...guardian.more].map((i) => i.href)).toEqual([
			"/guardian",
			"/guardian/announcements",
		]);
		const teacher = buildTeacherNav("FORMAL", 0, []);
		expect(allHrefs(teacher)).toEqual([
			"/teacher",
			"/teacher/notifications",
			"/teacher/announcements",
		]);
	});

	test("modul aktif memunculkan menunya dan bilah utama diisi ulang", () => {
		const student = buildStudentPortalNav("FORMAL", [
			"cbt",
			"library",
			"invoicing",
		]);
		const hrefs = [...student.primary, ...student.more].map((i) => i.href);
		expect(hrefs).toContain("/student/exams");
		expect(hrefs).toContain("/student/library");
		expect(hrefs).toContain("/student/invoices");
		expect(hrefs).not.toContain("/student/wallet");
		expect(hrefs).not.toContain("/student/counseling");
		// The bottom bar stays full (max 5) from the available "lainnya" items.
		expect(student.primary.length).toBe(5);
		expect(student.more.length).toBe(0);
	});

	test("tanpa daftar modul (kompatibilitas) tidak menyaring", () => {
		expect(buildStudentPortalNav("FORMAL").primary.length).toBe(5);
		expect(allHrefs(buildTeacherNav("FORMAL"))).toContain("/teacher/exams");
	});

	test("pesantren: tahfidz/ibadah/asrama ikut modul boarding", () => {
		const without = buildGuardianPortalNav("PESANTREN", ["invoicing"]);
		const withBoarding = buildGuardianPortalNav("PESANTREN", [
			"invoicing",
			"boarding",
		]);
		const hrefs = (n: typeof without) =>
			[...n.primary, ...n.more].map((i) => i.href);
		expect(hrefs(without)).not.toContain("/guardian/memorization");
		expect(hrefs(withBoarding)).toContain("/guardian/memorization");
		expect(hrefs(withBoarding)).toContain("/guardian/visits");
	});
});

describe("menu admin", () => {
	const admin = {
		roleCode: "INSTITUTION_ADMIN",
		isSuperadmin: false,
		institutionCategory: "FORMAL",
		scopeType: "INSTITUTION",
	};

	test("modul nonaktif tidak punya menu; portal siswa/wali tidak ditawarkan", () => {
		const hrefs = allHrefs(
			buildLiveNav({ ...admin, enabledModules: ["students"] }),
		);
		expect(hrefs.some((h) => h.startsWith("/modules/students"))).toBe(true);
		expect(hrefs.some((h) => h.startsWith("/modules/library"))).toBe(false);
		expect(hrefs).not.toContain("/student");
		expect(hrefs).not.toContain("/guardian");
		expect(hrefs).not.toContain("/public");
		expect(hrefs).not.toContain("/reports");
	});

	test("periode rapor muncul saat Akademik aktif", () => {
		const hrefs = allHrefs(
			buildLiveNav({ ...admin, enabledModules: ["academic"] }),
		);
		expect(hrefs).toContain("/reports");
		expect(hrefs).not.toContain("/teacher");
	});

	test("izin server menentukan menu pengelolaan", () => {
		const withoutManage = allHrefs(
			buildLiveNav({
				...admin,
				roleCode: "INSTITUTION_ADMIN",
				enabledModules: [],
				permissions: ["SELF_SERVICE"],
			}),
		);
		expect(withoutManage).not.toContain("/users");
		expect(withoutManage).toContain("/roles");
		const withManage = allHrefs(
			buildLiveNav({
				...admin,
				roleCode: "STAFF",
				enabledModules: [],
				permissions: ["MANAGE"],
			}),
		);
		expect(withManage).toContain("/users");
		expect(withManage).toContain("/apps");
	});
});

describe("menu modul dari manifest server (Fase 3)", () => {
	const kantin = {
		code: "kantin",
		name: "Kantin",
		category: "operations",
		menu: [
			{
				id: "home",
				label: "Kantin Sehat",
				icon: "cart",
				route: "/modules/kantin",
			},
			{
				id: "menu",
				label: "Menu harian",
				route: "/modules/kantin/menu",
				permission: "kantin.read",
			},
			{
				id: "atur",
				label: "Pengaturan",
				route: "/modules/kantin/atur",
				permission: "kantin.manage",
			},
		],
		pages: [
			{
				id: "menu",
				type: "list",
				entity: "kantin_menu",
				route: "/modules/kantin/menu",
			},
		],
	};
	const admin = {
		roleCode: "INSTITUTION_ADMIN",
		isSuperadmin: false,
		scopeType: "INSTITUTION",
	};

	test("paket aktif mendapat bagian menu sendiri", () => {
		const sections = buildLiveNav({
			...admin,
			enabledModules: ["kantin"],
			serverModules: [kantin],
		});
		const extra = sections.find((s) => s.title === "Plugin · Modul tambahan");
		expect(extra?.links[0]?.label).toBe("Kantin Sehat");
		expect(extra?.links[0]?.icon).toBe("cart");
		expect(extra?.links[0]?.children?.map((c) => c.href)).toEqual([
			"/modules/kantin/menu",
			"/modules/kantin/atur",
		]);
	});

	test("paket nonaktif atau modul bawaan tidak digandakan", () => {
		expect(serverModuleLinks([kantin], new Set(), true)).toEqual([]);
		const library = {
			...kantin,
			code: "library",
			menu: [{ id: "home", label: "X", route: "/modules/library" }],
		};
		expect(serverModuleLinks([library], new Set(["library"]), true)).toEqual(
			[],
		);
	});

	test("aksi manage butuh izin MANAGE", () => {
		expect(serverMenuAllowed("kantin.manage", false)).toBe(false);
		expect(serverMenuAllowed("kantin.manage", true)).toBe(true);
		expect(serverMenuAllowed("kantin.read", false)).toBe(true);
		expect(serverMenuAllowed(null, false)).toBe(true);
		const links = serverModuleLinks([kantin], new Set(["kantin"]), false);
		expect(links[0]?.children.map((c) => c.href)).toEqual([
			"/modules/kantin/menu",
		]);
	});

	test("format sel generik", () => {
		expect(formatCell(null)).toBe("—");
		expect(formatCell(true)).toBe("Ya");
		expect(formatCell(1500)).toBe("1.500");
		expect(formatCell("Nasi")).toBe("Nasi");
		expect(formatCell({ a: 1 })).toBe('{"a":1}');
	});
});

describe("K-51: sidebar per skala ruang kerja", () => {
	const admin = {
		roleCode: "FOUNDATION_ADMIN",
		isSuperadmin: false,
		institutionCategory: null as string | null,
	};

	test("K-60: yayasan melihat layar data dasar akademik saja", () => {
		const hrefs = allHrefs(
			buildLiveNav({
				...admin,
				scopeType: "FOUNDATION",
				enabledModules: ["academic"],
			}),
		);
		for (const key of [
			"tahun-ajaran",
			"periode",
			"mapel",
			"tingkat",
			"peminatan",
			"kurikulum",
			"kebijakan-penilaian",
		]) {
			expect(hrefs, key).toContain(viewHref("academic", key));
		}
		for (const key of [
			"penugasan",
			"rombel",
			"jadwal",
			"nilai",
			"rapor",
			"kenaikan",
			"penilaian",
		]) {
			expect(hrefs, key).not.toContain(viewHref("academic", key));
		}
	});

	test("lembaga tetap melihat semua layar akademik (K-60)", () => {
		const hrefs = allHrefs(
			buildLiveNav({
				...admin,
				roleCode: "INSTITUTION_ADMIN",
				scopeType: "INSTITUTION",
				institutionCategory: "FORMAL",
				enabledModules: ["academic", "timetable"],
			}),
		);
		for (const key of ["tahun-ajaran", "rombel", "nilai"]) {
			expect(hrefs, key).toContain(viewHref("academic", key));
		}
		// 63 modules: lesson schedules are now their own module (the Lesson Schedule facet).
		expect(hrefs, "jadwal").toContain(viewHref("timetable", "jadwal"));
		expect(hrefs, "jadwal").not.toContain(viewHref("academic", "jadwal"));
	});

	test("63 modul: layar faset tampil di menu fasetnya, bukan di menu induk", () => {
		const base = {
			...admin,
			roleCode: "INSTITUTION_ADMIN",
			scopeType: "INSTITUTION" as const,
			institutionCategory: "PESANTREN" as const,
		};
		const withFacet = allHrefs(
			buildLiveNav({
				...base,
				enabledModules: ["students", "boarding", "tahfidz"],
			}),
		);
		expect(withFacet).toContain(viewHref("tahfidz", "setoran"));
		expect(withFacet).not.toContain(viewHref("boarding", "setoran"));
		expect(withFacet).toContain(viewHref("boarding", "asrama"));
		const withoutFacet = allHrefs(
			buildLiveNav({ ...base, enabledModules: ["students", "boarding"] }),
		);
		expect(withoutFacet).not.toContain(viewHref("tahfidz", "setoran"));
		expect(withoutFacet).not.toContain(viewHref("boarding", "setoran"));
	});

	test("K-61: data dasar akademik hanya baca di lembaga turunan yayasan", () => {
		const academic = MODULES.find((m) => m.code === "academic");
		if (!academic) throw new Error("modul academic tidak ada");
		const viewOf = (key: string) => {
			const view = academic.views.find((v) => v.key === key);
			if (!view) throw new Error(`layar ${key} tidak ada`);
			return view;
		};
		const managed = [
			"tahun-ajaran",
			"periode",
			"tingkat",
			"peminatan",
			"kurikulum",
		];
		for (const key of managed) {
			const view = viewOf(key);
			expect(foundationManagedInContext(view, "INSTITUTION", "fid"), key).toBe(
				true,
			);
			// Standalone institutions (without a foundation) and foundations still write.
			expect(foundationManagedInContext(view, "INSTITUTION", null), key).toBe(
				false,
			);
			expect(foundationManagedInContext(view, "FOUNDATION", "fid"), key).toBe(
				false,
			);
		}
		// Institutions may add subjects of their own next to the ones the Foundation chose (K-75).
		expect(
			foundationManagedInContext(viewOf("mapel"), "INSTITUTION", "fid"),
		).toBe(false);
		// Operational academic screens can still be written by institutions under a foundation.
		const operational = viewOf("rombel");
		expect(foundationManagedInContext(operational, "INSTITUTION", "fid")).toBe(
			false,
		);
	});

	test("yayasan: modul operasional lembaga tidak tampil walau aktif di data lama", () => {
		const all = [
			"academic",
			"accounting",
			"appraisals",
			"approvals",
			"assets",
			"attendance",
			"blog",
			"cbt",
			"counseling",
			"courses",
			"discipline",
			"elearning",
			"employees",
			"expenses",
			"id_cards",
			"inventory",
			"invoicing",
			"letters",
			"library",
			"payroll",
			"pos",
			"recruitment",
			"sign",
			"student_affairs",
			"students",
			"teaching_modules",
			"time_off",
			"wallet",
			"website",
		];
		const sections = buildLiveNav({
			...admin,
			scopeType: "FOUNDATION",
			enabledModules: all,
		});
		const hrefs = allHrefs(sections);
		// Institution operational modules do not show in foundations.
		for (const code of INSTITUTION_ONLY_MODULES) {
			expect(
				hrefs.some((h) => h.startsWith(`/modules/${code}`)),
				code,
			).toBe(false);
		}
		// Basic data / summary finance / shared cross-institution modules still show.
		expect(hrefs.some((h) => h.startsWith("/modules/invoicing"))).toBe(true);
		expect(hrefs.some((h) => h.startsWith("/modules/students"))).toBe(true);
		expect(hrefs.some((h) => h.startsWith("/modules/approvals"))).toBe(true);
		expect(hrefs.some((h) => h.startsWith("/modules/id_cards"))).toBe(true);
		expect(hrefs.some((h) => h.startsWith("/modules/attendance"))).toBe(true);
		// Institution-level tools do not show in foundations.
		expect(hrefs).not.toContain("/reports");
		expect(hrefs).not.toContain("/operations");
		// K-51/K-60: 29 active modules in the dev DB → basic data, summary finance, and shared
		// foundation menus (id_cards & attendance included; academics only has basic data screens;
		// payroll includes its rates, accounting its journal accounts, students its guardians,
		// wallets the recap between institutions).
		expect(hrefs.length).toBeLessThanOrEqual(100);
		const moduleRoots = new Set(
			hrefs
				.filter((h) => h.startsWith("/modules/"))
				.map((h) => h.split("/").slice(0, 3).join("/")),
		);
		expect(moduleRoots.size).toBeLessThanOrEqual(18);
	});

	test("yayasan dengan 0 modul: tautan inti tanpa isi disembunyikan", () => {
		const hrefs = allHrefs(
			buildLiveNav({
				...admin,
				scopeType: "FOUNDATION",
				enabledModules: [],
				hasNumbering: false,
				hasSharing: false,
				hasMobileBranding: false,
			}),
		);
		expect(hrefs).not.toContain("/numbering");
		expect(hrefs).not.toContain("/sharing");
		expect(hrefs).not.toContain("/mobile");
		expect(hrefs).toContain("/users");
		expect(hrefs).toContain("/roles");
		expect(hrefs).toContain("/settings");
	});

	test("lembaga: modul operasional tetap tampil dan menunya sama dengan sebelumnya", () => {
		const sections = buildLiveNav({
			...admin,
			roleCode: "INSTITUTION_ADMIN",
			scopeType: "INSTITUTION",
			enabledModules: ["academic", "attendance", "cbt", "pos"],
		});
		const hrefs = allHrefs(sections);
		for (const code of ["academic", "attendance", "cbt", "pos"]) {
			expect(
				hrefs.some((h) => h.startsWith(`/modules/${code}`)),
				code,
			).toBe(true);
		}
		expect(hrefs).toContain("/reports");
		// K-53 P2-3: `/operations` is no longer a menu link — its actions live in each module.
		expect(hrefs).not.toContain("/operations");
	});

	test("daftar modul lembaga di FE sama dengan manifest appliesto.scopes", async () => {
		const fs = await import("node:fs");
		const path = await import("node:path");
		const dir = path.resolve(
			import.meta.dir,
			"../../../../../../../backend/crates/modules",
		);
		const found: string[] = [];
		for (const entry of fs.readdirSync(dir)) {
			const dirPath = path.join(dir, entry);
			if (!fs.statSync(dirPath).isDirectory()) continue;
			for (const file of fs.readdirSync(dirPath)) {
				if (!file.endsWith(".module.json")) continue;
				const manifest = JSON.parse(
					fs.readFileSync(path.join(dirPath, file), "utf8"),
				) as {
					id: string;
					kind?: string;
					applies_to?: { scopes?: string[] };
				};
				if (
					manifest.kind === "domain" &&
					manifest.applies_to?.scopes?.length === 1 &&
					manifest.applies_to.scopes[0] === "institution"
				) {
					found.push(manifest.id);
				}
			}
		}
		expect([...INSTITUTION_ONLY_MODULES].sort()).toEqual(found.sort());
	});
});

describe("menu per peran (K-81)", () => {
	const everything = MODULES.map((m) => m.code);
	const navFor = (code: string, category = "FORMAL") => ({
		enabledModules: everything,
		roleCode: code,
		isSuperadmin: false,
		institutionCategory: category,
		scopeType: "INSTITUTION",
		permissions: roleByCode(code).grants,
	});
	const staff = ROLES.filter(
		(role) => role.area === "admin" && !role.code.includes("ADMIN"),
	).map((role) => role.code);
	const teachingScreens = MODULES.flatMap((m) =>
		m.views
			.filter((v) => [v.read].flat().includes("TEACHING_READ"))
			.map((v) => viewHref(m.code, v.key)),
	);

	test("hanya guru yang ditawari ruang pengajar", () => {
		for (const code of staff)
			expect(allHrefs(buildLiveNav(navFor(code))), code).not.toContain(
				"/teacher",
			);
		expect(allHrefs(buildLiveNav(navFor("TEACHER")))).toContain("/teacher");
	});

	test("layar mengajar hanya untuk guru, pimpinan, dan admin", () => {
		expect(teachingScreens.length).toBeGreaterThan(0);
		for (const category of ["FORMAL", "PESANTREN", "DINIYAH", "HIGHER_ED"])
			for (const code of staff.filter((role) => role !== "PRINCIPAL")) {
				const hrefs = allHrefs(buildLiveNav(navFor(code, category)));
				expect(
					teachingScreens.filter((href) => hrefs.includes(href)),
					`${code} ${category}`,
				).toEqual([]);
			}
		for (const code of ["PRINCIPAL", "INSTITUTION_ADMIN", "TEACHER"])
			expect(allHrefs(buildLiveNav(navFor(code))), code).toContain(
				viewHref("academic", "buku-nilai"),
			);
	});

	test("menu tidak menawarkan daftar yang pasti ditolak server", () => {
		const managerOnly = MODULES.flatMap((m) =>
			m.views
				.filter((v) => !v.custom && managersOnly(v.table, v.module))
				.map((v) => ({ table: v.table, href: viewHref(m.code, v.key) })),
		);
		expect(managerOnly.length).toBeGreaterThan(0);
		for (const { code, grants } of ROLES.filter(
			(role) => !role.grants.includes("MANAGE"),
		)) {
			const hrefs = allHrefs(
				buildLiveNav({ ...navFor(code), permissions: grants }),
			);
			expect(
				managerOnly
					.filter(({ table, href }) => hrefs.includes(href) && !readsRows(grants, table))
					.map(({ href }) => href),
				code,
			).toEqual([]);
		}
	});

	test("periode rapor hanya untuk peran yang mengurus akademik", () => {
		const seen = staff.filter((code) =>
			allHrefs(buildLiveNav(navFor(code))).includes("/reports"),
		);
		expect(seen.sort()).toEqual(["OPERATOR", "PRINCIPAL", "STAFF"]);
	});

	test("setiap pegawai menemukan layanan kepegawaiannya sendiri", () => {
		for (const code of staff)
			expect(allHrefs(buildLiveNav(navFor(code))), code).toContain(
				"/staff/payslips",
			);
	});

	test("setiap peran petugas punya menu untuk pekerjaannya", () => {
		for (const code of staff) {
			const modules = allHrefs(buildLiveNav(navFor(code, "PESANTREN"))).filter(
				(href) => href.startsWith("/modules/"),
			);
			expect(modules.length, code).toBeGreaterThan(0);
		}
	});

	test("menu toko hanya berisi toko dan layanan pribadi", () => {
		for (const code of ["CASHIER", "STORE_MANAGER"]) {
			const nav = buildStoreNav(navFor(code));
			for (const href of allHrefs(nav))
				expect(
					/^\/(store$|notifications$|staff(\/|$)|modules\/(pos|parent_shop)\/)/.test(
						href,
					),
					`${code} ${href}`,
				).toBe(true);
			expect(allHrefs(nav)).toContain(viewHref("pos", "kasir"));
		}
		const cashier = allHrefs(buildStoreNav(navFor("CASHIER")));
		expect(cashier).not.toContain(viewHref("pos", "pemasok"));
		expect(cashier).not.toContain(viewHref("pos", "laporan"));
		expect(
			allHrefs(buildStoreNav({ ...navFor("CASHIER"), enabledModules: [] })),
		).toEqual(["/store", "/notifications"]);
	});
});

describe("label navigasi tunggal (K-53 P2-3)", () => {
	const admin = {
		roleCode: "INSTITUTION_ADMIN",
		isSuperadmin: false,
		institutionCategory: "FORMAL",
		scopeType: "INSTITUTION",
	};
	const labels = (
		sections: { links: { label: string; children?: { label: string }[] }[] }[],
	) =>
		sections.flatMap((s) =>
			s.links.flatMap((l) => [
				l.label,
				...(l.children ?? []).map((c) => c.label),
			]),
		);

	test("tidak ada dua sebutan untuk layar persetujuan yang sama", () => {
		const all = labels(
			buildLiveNav({
				...admin,
				enabledModules: ["approvals"],
				pendingApprovals: 2,
			}),
		);
		expect(all).toContain("Persetujuan masuk");
		expect(all).not.toContain("Kotak persetujuan");
	});

	test("label peran sama dengan judul halaman /roles", () => {
		const manage = labels(buildLiveNav({ ...admin, enabledModules: [] }));
		expect(manage).toContain("Peran & izin");
		expect(manage).not.toContain("Peran saya");
		const staff = labels(
			buildLiveNav({
				...admin,
				roleCode: "TEACHER",
				enabledModules: [],
				permissions: ["SELF_SERVICE"],
			}),
		);
		expect(staff).toContain("Peran saya");
		expect(staff).not.toContain("Peran & izin");
	});

	test("periode rapor tidak punya tampilan menu ganda dari modul academic", () => {
		const academic = MODULES.find((m) => m.code === "academic")!;
		const visible = academic.views.filter(
			(v) => !v.hidden && v.table === "rpt_report_periods",
		);
		expect(visible).toEqual([]);
	});
});

describe("ruang pengajar", () => {
	const input = (category = "FORMAL") => ({
		roleCode: "TEACHER",
		isSuperadmin: false,
		institutionCategory: category,
		scopeType: "INSTITUTION",
		enabledModules: MODULES.map((m) => m.code),
		permissions: roleByCode("TEACHER").grants,
	});

	test("menu mengajar membuka layar yang bisa diisi", () => {
		for (const category of [
			"FORMAL",
			"PESANTREN",
			"DINIYAH",
			"NON_FORMAL",
			"HIGHER_ED",
		]) {
			const pages = buildTeacherNav(category).flatMap((s) => s.links);
			for (const { href, label } of pages) {
				const target = portalTarget(href);
				const screen = teachingScreen(href, input(category));
				if (target?.kind === "module")
					expect(screen, `${category} ${label}`).toStartWith("/modules/");
				else expect(screen).toBe(href);
			}
		}
	});

	test("layar mengikuti modul yang aktif", () => {
		expect(teachingScreen("/teacher/schedule", input())).toBe(
			"/modules/timetable/weekly-schedules",
		);
		const without = {
			...input(),
			enabledModules: ["academic"],
		};
		expect(teachingScreen("/teacher/lms", without)).toBeNull();
		expect(allHrefs(buildTeachingNav(without))).not.toContain(
			"/modules/elearning/classes",
		);
	});

	test("semua layar modul lain tetap terjangkau", () => {
		const hrefs = allHrefs(buildTeachingNav(input()));
		expect(hrefs).toContain("/modules/academic/learning-objectives");
		expect(hrefs).toContain("/modules/question_bank/question-banks");
		expect(hrefs).not.toContain("/teacher/grades");
	});
});
