import { describe, expect, test } from "bun:test";
import type { LicenseStatusItem } from "@edutren/api-client";

import { licenseNotices } from "./license";

function item(overrides: Partial<LicenseStatusItem> = {}): LicenseStatusItem {
	return {
		org_name: "SMP Contoh",
		org_type: "INSTITUTION",
		status: "VALID",
		development: false,
		checked_at: "2026-12-20T00:00:00Z",
		lock_after: "2026-12-27T00:00:00Z",
		locked: false,
		report_overdue: false,
		last_report_failed: false,
		latest_version: null,
		update_outdated: false,
		update_required: false,
		warning_code: null,
		warning_total: null,
		warning_quota: null,
		...overrides,
	};
}

describe("pemberitahuan lisensi", () => {
	test("lisensi sehat tidak menampilkan apa pun", () => {
		expect(licenseNotices({ enforced: true, licenses: [item()] })).toEqual([]);
		expect(licenseNotices(null)).toEqual([]);
	});

	test("dicabut, kedaluwarsa, dan terkunci bernada bahaya", () => {
		const [revoked] = licenseNotices({
			enforced: true,
			licenses: [item({ status: "REVOKED", locked: true })],
		});
		expect(revoked?.tone).toBe("danger");
		expect(revoked?.title).toBe("Lisensi dicabut");
		const [locked] = licenseNotices({
			enforced: true,
			licenses: [item({ locked: true })],
		});
		expect(locked?.title).toBe("Aplikasi terkunci");
	});

	test("laporan tertunda menyebut batas waktu dalam WIB", () => {
		const [late] = licenseNotices({
			enforced: true,
			licenses: [item({ report_overdue: true })],
		});
		expect(late?.tone).toBe("warning");
		expect(late?.body).toContain("WIB");
	});

	test("mode pengembangan, pembaruan, dan kuota", () => {
		const notices = licenseNotices({
			enforced: true,
			licenses: [
				item({
					development: true,
					update_outdated: true,
					update_required: true,
					latest_version: "1.5.0",
					warning_code: "managed_quota_exceeded",
					warning_total: 450,
					warning_quota: 400,
				}),
			],
		});
		expect(notices.map((n) => n.title)).toEqual([
			"Pembaruan keamanan tersedia",
			"Pengguna melebihi kuota",
			"Mode pengembangan",
		]);
		expect(notices[1]?.body).toContain("450 dari kuota 400");
	});

	test("batas pengguna lisensi uji menyebut sebabnya, bukan koneksi", () => {
		const notices = licenseNotices({
			enforced: true,
			licenses: [
				item({
					status: "PENDING",
					locked: true,
					development: true,
					warning_code: "development_user_limit_exceeded",
					warning_total: 120,
					warning_quota: 100,
				}),
			],
		});
		expect(notices.map((n) => n.title)).toEqual([
			"Batas pengguna lisensi uji terlampaui",
			"Mode pengembangan",
		]);
		expect(notices[0]?.tone).toBe("danger");
		expect(notices[0]?.body).toContain("120 dari batas 100");
		expect(notices[0]?.body).not.toContain("koneksi internet");
	});

	test("batas pengguna Paket Gratis memberi peringatan untuk upgrade", () => {
		const notices = licenseNotices({
			enforced: true,
			licenses: [
				item({
					warning_code: "free_user_limit_exceeded",
					warning_total: 235,
					warning_quota: 200,
				}),
			],
		});
		expect(notices[0]?.tone).toBe("warning");
		expect(notices[0]?.title).toBe("Batas pengguna Paket Gratis terlampaui");
		expect(notices[0]?.body).toContain("235 dari batas 200");
	});
});
