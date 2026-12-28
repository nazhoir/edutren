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
	test("server bertanda tangan hanya menerima token v4.public", () => {
		expect(licenseTokenProblem("", true)).toContain("wajib diisi");
		expect(licenseTokenProblem("PSTR-XXXX-XXXX-XXXX", true)).toContain(
			"v4.public.",
		);
		expect(
			licenseTokenProblem("EDT1.cGF5bG9hZA.tanda-tangan_ok", true),
		).toContain("v4.public.");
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

	test("mode pengembangan menerima token minimal 8 karakter", () => {
		expect(licenseTokenProblem("token-lama-123", false)).toBeNull();
		expect(licenseTokenProblem("pendek", false)).toContain("wajib diisi");
		expect(licenseTokenProblem("v4.public.cGF5bG9hZA", false)).toBeNull();
	});
});

describe("pesan galat lisensi", () => {
	test("token dicabut dan aktivasi gagal dijelaskan spesifik", () => {
		expect(licenseErrorText("LICENSE_REVOKED", "fallback")).toContain(
			"dicabut",
		);
		expect(
			licenseErrorText("LICENSE_ACTIVATION_UNAVAILABLE", "fallback"),
		).toContain("tidak dapat dihubungi");
		expect(licenseErrorText("KODE_LAIN", "pesan server")).toBe("pesan server");
	});

	test("lisensi pengembangan di server uji menyebut domain dan IP", () => {
		const domain = licenseErrorText(
			"LICENSE_DEVELOPMENT_DOMAIN_NOT_ALLOWED",
			"x",
		);
		expect(domain).toContain("server uji");
		expect(domain).toContain("mendaftarkan domain");
		expect(
			licenseErrorText("LICENSE_DEVELOPMENT_IP_NOT_ALLOWED", "x"),
		).toContain("IP server ini");
		expect(licenseErrorText("LICENSE_DEVELOPMENT_USER_LIMIT", "x")).toContain(
			"batas lisensi pengembangan",
		);
		expect(
			licenseErrorText("LICENSE_DEVELOPMENT_DOMAIN_REQUIRED", "x"),
		).toContain("alamat aplikasi");
	});
});
