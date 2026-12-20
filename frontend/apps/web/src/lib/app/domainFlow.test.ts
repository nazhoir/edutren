// Pengaturan domain bertahap: muatan pola, hostname yang dibentuk, validasi
// langkah, dan pemeriksaan hostname kustom.
import { describe, expect, test } from "bun:test";

import {
	customHostnameProblem,
	DOMAIN_STEPS,
	type DomainDraft,
	domainPayload,
	patternHosts,
	stepProblem,
} from "./domainFlow";

const MODULES = [
	{ code: "akademik", name: "Akademik" },
	{ code: "ppdb", name: "PPDB" },
	{ code: "library", name: "Perpustakaan" },
];
const GROUPS = [{ code: "education", label: "Pendidikan" }];

function draft(overrides: Partial<DomainDraft> = {}): DomainDraft {
	return {
		mode: "SUBDOMAIN",
		domain: "sekolah.sch.id",
		moduleLabels: { akademik: "akademik", ppdb: "ppdb" },
		groupLabels: {},
		enabledModules: MODULES,
		installedGroups: GROUPS,
		...overrides,
	};
}

describe("pola domain", () => {
	test("tiga langkah berurutan", () => {
		expect(DOMAIN_STEPS.map((item) => item.number)).toEqual([1, 2, 3]);
	});

	test("SINGLE tidak mengirim label, SUBDOMAIN membuang label kosong", () => {
		expect(domainPayload(draft({ mode: "SINGLE" }))).toEqual({
			mode: "SINGLE",
			domain: "sekolah.sch.id",
			modules: [],
			groups: [],
		});
		const payload = domainPayload(
			draft({ moduleLabels: { akademik: "akademik", library: " " } }),
		);
		expect(payload.modules).toEqual([
			{ module_code: "akademik", subdomain: "akademik" },
		]);
		expect(payload.groups).toEqual([]);
	});

	test("hostname pola: domain dasar, modul berlabel, dan grup berlabel", () => {
		expect(patternHosts(draft({ mode: "SINGLE" }))).toEqual([
			{
				hostname: "sekolah.sch.id",
				targetType: "WORKSPACE",
				targetCode: null,
				target: "Semua modul",
			},
		]);
		const hosts = patternHosts(
			draft({ groupLabels: { education: "pendidikan" } }),
		);
		expect(hosts.map((host) => host.hostname)).toEqual([
			"sekolah.sch.id",
			"akademik.sekolah.sch.id",
			"ppdb.sekolah.sch.id",
			"pendidikan.sekolah.sch.id",
		]);
		expect(hosts[3].targetCode).toBe("education");
	});

	test("domain kosong belum membentuk hostname", () => {
		expect(patternHosts(draft({ domain: "  " }))).toEqual([]);
	});
});

describe("validasi langkah", () => {
	test("langkah 1 menolak domain kosong", () => {
		expect(stepProblem(draft({ domain: "" }), 1)).toContain("wajib diisi");
		expect(stepProblem(draft(), 1)).toBeNull();
	});

	test("langkah 2 menuntut minimal satu modul saat SUBDOMAIN", () => {
		expect(stepProblem(draft({ enabledModules: [] }), 2)).toContain(
			"minimal satu modul",
		);
		expect(
			stepProblem(draft({ enabledModules: [], mode: "SINGLE" }), 2),
		).toBeNull();
	});

	test("langkah 2 menolak label tidak sah", () => {
		expect(
			stepProblem(draft({ moduleLabels: { ppdb: "ppdb_2" } }), 2),
		).toContain("hanya huruf, angka, dan tanda hubung");
	});

	test("langkah 3 tidak memblokir", () => {
		expect(stepProblem(draft({ domain: "" }), 3)).toBeNull();
	});
});

describe("hostname kustom", () => {
	test("wajib nama domain penuh dan belum terpakai", () => {
		expect(customHostnameProblem("", [])).toContain("lebih dulu");
		expect(customHostnameProblem("erp", [])).toContain("nama domain penuh");
		expect(customHostnameProblem("http://erp.sekolahku.com", [])).toContain(
			"nama domain penuh",
		);
		expect(
			customHostnameProblem("ERP.Sekolahku.com", ["erp.sekolahku.com"]),
		).toContain("sudah terdaftar");
		expect(
			customHostnameProblem("erp.sekolahku.com", ["lain.sekolahku.com"]),
		).toBeNull();
	});
});
