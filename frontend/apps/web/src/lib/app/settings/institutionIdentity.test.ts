import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
	identityFields,
	identityPayload,
	visibleIdentifiers,
} from "./institutionIdentity";

const emptyValues = { npsn: "", nsm: "", nspp: "", nsmd: "" };

describe("nomor statistik per jenis lembaga", () => {
	test("sekolah formal memakai NPSN; madrasah juga NSM", () => {
		expect(identityFields({ category: "FORMAL", subType: "SD" })).toEqual({
			npsn: true,
			nsm: false,
			nspp: false,
			nsmd: false,
		});
		for (const subType of ["MI", "MTS", "MA"]) {
			expect(identityFields({ category: "FORMAL", subType })).toEqual({
				npsn: true,
				nsm: true,
				nspp: false,
				nsmd: false,
			});
		}
	});

	test("pondok pesantren memakai NSPP saja", () => {
		expect(
			identityFields({ category: "PESANTREN", subType: "PONDOK_SALAF" }),
		).toEqual({ npsn: false, nsm: false, nspp: true, nsmd: false });
		expect(
			identityFields({ category: "PESANTREN", subType: "PONDOK_MODERN" }),
		).toEqual({ npsn: false, nsm: false, nspp: true, nsmd: false });
	});

	test("pendidikan diniyah memakai NSM atau NSMD sesuai jenisnya", () => {
		expect(identityFields({ category: "DINIYAH", diniyahType: "PDF" })).toEqual(
			{ npsn: false, nsm: true, nspp: false, nsmd: false },
		);
		expect(identityFields({ category: "DINIYAH", diniyahType: "SPM" })).toEqual(
			{ npsn: false, nsm: true, nspp: false, nsmd: false },
		);
		expect(identityFields({ category: "DINIYAH", diniyahType: "MDT" })).toEqual(
			{ npsn: false, nsm: false, nspp: false, nsmd: true },
		);
	});

	test("non-formal dan perguruan tinggi memakai NPSN", () => {
		for (const category of ["NON_FORMAL", "HIGHER_ED"] as const) {
			expect(identityFields({ category })).toEqual({
				npsn: true,
				nsm: false,
				nspp: false,
				nsmd: false,
			});
		}
	});

	test("tidak pernah keempat nomor tampil sekaligus", () => {
		const inputs = [
			{ category: "FORMAL", subType: "MI" },
			{ category: "PESANTREN", subType: "PONDOK_SALAF" },
			{ category: "DINIYAH", diniyahType: "MDT" },
			{ category: "DINIYAH", diniyahType: "PDF" },
			{ category: "NON_FORMAL" },
			{ category: "HIGHER_ED" },
		] as const;
		for (const input of inputs) {
			const fields = identityFields(input);
			const shown = visibleIdentifiers(input);
			expect(shown.length).toBeGreaterThan(0);
			expect(shown.length).toBeLessThan(4);
			expect(shown.map((field) => field.key)).toEqual(
				(["npsn", "nsm", "nspp", "nsmd"] as const).filter((key) => fields[key]),
			);
		}
	});

	test("NPSN dan NSM madrasah tampil dalam urutan formulir", () => {
		expect(
			visibleIdentifiers({ category: "FORMAL", subType: "MTS" }).map(
				(field) => field.key,
			),
		).toEqual(["npsn", "nsm"]);
	});
});

describe("payload nomor statistik", () => {
	test("hanya nomor yang relevan yang dikirim", () => {
		const values = {
			npsn: " 12345678 ",
			nsm: " 121234567890 ",
			nspp: " 510000000001 ",
			nsmd: " 131234567890 ",
		};
		expect(
			identityPayload(
				{ category: "PESANTREN", subType: "PONDOK_SALAF" },
				values,
			),
		).toEqual({
			npsn: undefined,
			nsm: undefined,
			nspp: "510000000001",
			nsmd: undefined,
		});
		expect(
			identityPayload({ category: "DINIYAH", diniyahType: "MDT" }, values),
		).toEqual({
			npsn: undefined,
			nsm: undefined,
			nspp: undefined,
			nsmd: "131234567890",
		});
	});

	test("nilai kosong tidak dikirim dan huruf dinormalkan", () => {
		expect(
			identityPayload(
				{ category: "FORMAL", subType: "SD" },
				{ ...emptyValues, npsn: "  a1b2c3  " },
			),
		).toEqual({
			npsn: "A1B2C3",
			nsm: undefined,
			nspp: undefined,
			nsmd: undefined,
		});
	});
});

describe("formulir tambah lembaga", () => {
	const source = readFileSync(
		join(import.meta.dir, "WorkspaceSetup.svelte"),
		"utf8",
	);

	test("kategori Pondok pesantren tersedia", () => {
		expect(source).toContain(
			'{ value: "PESANTREN", label: "Pondok pesantren" }',
		);
	});

	test("nomor statistik dirender di bawah jenis lembaga, sebelum kalender", () => {
		const category = source.indexOf("Jenis lembaga</span>");
		const identifiers = source.indexOf("{#each identifiers as field");
		const calendar = source.indexOf("Kalender bulan");
		expect(category).toBeGreaterThan(-1);
		expect(identifiers).toBeGreaterThan(category);
		expect(calendar).toBeGreaterThan(identifiers);
	});

	test("tidak ada lagi select jenis lembaga kedua tanpa kondisional", () => {
		expect(source.match(/>Jenis lembaga</g)?.length ?? 0).toBe(1);
	});
});
