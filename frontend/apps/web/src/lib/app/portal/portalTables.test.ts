import { describe, expect, mock, test } from "bun:test";

mock.module("#lib", () => ({ session: {} }));

const { PORTAL_ROUTES } = await import("../shell/portalRoutes");
const { PORTAL_TABLES, portalFields, portalOpeners, portalRequest } = await import(
	"./portalTables"
);
const { acceptedFields } = await import("../data/form");
const { writeEndpointForTable } = await import("../adapter");

const lists = Object.entries(PORTAL_ROUTES).flatMap(([path, target]) =>
	target.kind === "portal"
		? [{ path, home: `/${path.split("/")[1]}`, endpoint: target.endpoint }]
		: [],
);

describe("daftar portal", () => {
	test("setiap halaman punya kolom yang dikenal, tanpa id mentah", () => {
		for (const { path, home, endpoint } of lists) {
			const spec = PORTAL_TABLES[endpoint];
			expect(spec, path).toBeDefined();
			const fields = portalFields(endpoint, home);
			// A misspelled column would silently disappear from the page.
			expect(fields.length, path).toBe(
				spec.columns.length + (home === "/guardian" ? 1 : 0),
			);
			for (const field of fields) {
				expect(field.name, path).not.toMatch(/_id$|hash|token/);
				expect(field.label, `${path} ${field.name}`).not.toMatch(/_/);
			}
			expect(new Set(fields.map((field) => field.label)).size, path).toBe(
				fields.length,
			);
		}
	});

	test("rapor terbit bisa dicetak siswa dan wali", () => {
		const [open] = portalOpeners(
			"/api/v1/portal/academic/report-cards",
			"/student",
			[],
		);
		expect(open?.label).toBe("Cetak rapor");
		expect(open?.shown({ id: "1", status: "PUBLISHED" })).toBe(true);
		const pages = lists.filter((page) =>
			page.endpoint.endsWith("/portal/academic/report-cards"),
		);
		expect(pages.map((page) => page.home).sort()).toEqual([
			"/guardian",
			"/student",
		]);
	});

	test("hanya wali yang membayar dari dompet, selama ada sisa dan modul dompet aktif", () => {
		const labels = (home: string, modules: string[], row: object) =>
			portalOpeners("/api/v1/portal/invoicing", home, modules)
				.filter((open) => open.shown({ id: "1", ...row }))
				.map((open) => open.label);
		const unpaid = { status: "UNPAID", total_minor: 100, paid_minor: 0 };
		const partial = { status: "PARTIAL", total_minor: 100, paid_minor: 40 };
		const paid = { status: "PAID", total_minor: 100, paid_minor: 100 };
		const pay = "Bayar dari dompet";
		const receipt = "Unduh kuitansi";
		expect(labels("/guardian", ["wallet"], unpaid)).toEqual([pay]);
		expect(labels("/guardian", ["wallet"], partial)).toEqual([pay, receipt]);
		expect(labels("/guardian", ["wallet"], paid)).toEqual([receipt]);
		expect(labels("/guardian", [], unpaid)).toEqual([]);
		expect(labels("/student", ["wallet"], partial)).toEqual([receipt]);
		for (const status of ["VOID", "CREDITED"])
			expect(
				labels("/guardian", ["wallet"], { ...unpaid, status }),
			).not.toContain(pay);
	});

	test("formulir pengajuan hanya mengirim isian yang diterima server", () => {
		for (const { path, home, endpoint } of lists) {
			const request = portalRequest(endpoint, home);
			if (!request) continue;
			const { view, fields } = request.form;
			const offers = [PORTAL_TABLES[endpoint].add ?? []].flat();
			expect(fields.map((field) => field.name).sort(), path).toEqual(
				offers.find((add) => add.homes.includes(home))?.fields.toSorted() ?? [],
			);
			if (request.endpoint) continue;
			const target = writeEndpointForTable(view.table, view.module, "post");
			expect(target, path).not.toBeNull();
			expect(
				acceptedFields(target as string, view.table, fields, false).length,
				path,
			).toBe(fields.length);
		}
	});

	test("wali dan siswa mengirim lewat rute portal, bukan rute staf", () => {
		for (const { path, home, endpoint } of lists) {
			const request = portalRequest(endpoint, home);
			if (!request || home === "/teacher" || home === "/staff") continue;
			expect(request.endpoint, path).toStartWith("/api/v1/portal/");
			for (const field of request.form.fields)
				if (field.kind === "entity" || field.kind === "person")
					expect(field.endpoint, `${path} ${field.name}`).toStartWith(
						"/api/v1/portal/",
					);
		}
	});

	test("halaman yang menawarkan pengajuan", () => {
		const offered = lists
			.filter(({ home, endpoint }) => portalRequest(endpoint, home))
			.map(({ path }) => path);
		expect(offered.sort()).toEqual([
			"/guardian/letters",
			"/staff/claims",
			"/staff/leave",
			"/staff/letters",
			"/student/counseling",
			"/student/letters",
			"/teacher/claims",
			"/teacher/leave",
			"/teacher/letters",
		]);
	});
});
