// Navigation audit Phase 5: the setup wizard (active step) and client-side license token
// validation before it is sent to the server.
import { describe, expect, test } from "bun:test";

import {
	licenseErrorText,
	licenseTokenProblem,
	SETUP_STEPS,
	setupStepState,
} from "./setup";

describe("langkah penyiapan", () => {
	test("lima langkah berurutan dan berakhir di Selesai", () => {
		expect(SETUP_STEPS).toEqual([
			"Admin instans",
			"Ruang kerja",
			"Modul",
			"Domain",
			"Selesai",
		]);
		expect(setupStepState(1, 3)).toBe("done");
		expect(setupStepState(3, 3)).toBe("current");
		expect(setupStepState(4, 3)).toBe("upcoming");
	});
});

describe("format token lisensi", () => {
	test("server bertanda tangan mewajibkan EDT1 tiga segmen", () => {
		expect(licenseTokenProblem("", true)).toContain("wajib diisi");
		expect(licenseTokenProblem("PSTR-XXXX-XXXX-XXXX", true)).toContain("EDT1.");
		expect(licenseTokenProblem("EDT1.hanya-dua", true)).toContain("tiga");
		expect(licenseTokenProblem("EDT1.a.b.c", true)).toContain("tiga");
		expect(licenseTokenProblem("EDT1..sig", true)).toContain("tiga");
		expect(licenseTokenProblem("EDT1.payload spasi.sig", true)).toContain(
			"tiga",
		);
		expect(
			licenseTokenProblem("EDT1.cGF5bG9hZA.tanda-tangan_ok", true),
		).toBeNull();
	});

	test("token dashboard Edutren (v4.public) diterima", () => {
		expect(
			licenseTokenProblem(
				"v4.public.eyJpc3MiOiJ4In0abc_-.eyJraWQiOiJrNCJ9",
				true,
			),
		).toBeNull();
		expect(licenseTokenProblem("v4.public.eyJpc3MiOiJ4In0", true)).toBeNull();
		expect(licenseTokenProblem("v4.public.", true)).toContain("tidak lengkap");
		expect(licenseTokenProblem("v4.public.a.b.c", true)).toContain(
			"tidak lengkap",
		);
		expect(licenseTokenProblem("v4.public.ada spasi", true)).toContain(
			"tidak lengkap",
		);
	});

	test("kode galat dashboard Edutren dijelaskan", () => {
		expect(licenseErrorText("LICENSE_BOUND_ELSEWHERE", "x")).toContain(
			"instalasi lain",
		);
		expect(licenseErrorText("LICENSE_TOKEN_STALE", "x")).toContain(
			"token terbaru",
		);
		expect(licenseErrorText("LICENSE_ORG_TYPE_MISMATCH", "x")).toContain(
			"token yayasan",
		);
	});

	test("mode lama tetap menerima token minimal 8 karakter", () => {
		expect(licenseTokenProblem("token-lama-123", false)).toBeNull();
		expect(licenseTokenProblem("pendek", false)).toContain("wajib diisi");
		expect(licenseTokenProblem("EDT1.cGF5bG9hZA.sig", false)).toBeNull();
	});
});

describe("pesan galat lisensi", () => {
	test("IP mismatch dan token dicabut dijelaskan spesifik", () => {
		expect(licenseErrorText("LICENSE_IP_MISMATCH", "fallback")).toContain(
			"satu IP server",
		);
		expect(licenseErrorText("LICENSE_REVOKED", "fallback")).toContain(
			"dicabut",
		);
		expect(
			licenseErrorText("LICENSE_ACTIVATION_UNAVAILABLE", "fallback"),
		).toContain("tidak dapat dihubungi");
		expect(licenseErrorText("KODE_LAIN", "pesan server")).toBe("pesan server");
	});
});
