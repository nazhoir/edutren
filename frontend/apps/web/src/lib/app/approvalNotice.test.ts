import { describe, expect, test } from "bun:test";

import { approverRoles, pendingApprovalNotice } from "./approvalNotice";

describe("pesan persetujuan menyebut tujuan", () => {
	test("mengambil peran penyetuju unik dari balasan 202", () => {
		expect(
			approverRoles({ approver_roles: ["INSTITUTION_ADMIN", "HR"] }),
		).toEqual(["INSTITUTION_ADMIN", "HR"]);
		expect(
			approverRoles({
				approver_roles: ["HR", "HR", " ", 7, null] as unknown[],
			}),
		).toEqual(["HR"]);
		expect(approverRoles({})).toEqual([]);
		expect(approverRoles(null)).toEqual([]);
	});

	test("menyusun kalimat dengan label peran bahasa Indonesia", () => {
		expect(pendingApprovalNotice(["INSTITUTION_ADMIN"])).toBe(
			"Diajukan untuk persetujuan kepada Admin lembaga.",
		);
		expect(pendingApprovalNotice(["PRINCIPAL", "TREASURER"])).toBe(
			"Diajukan untuk persetujuan kepada Kepala sekolah / pimpinan dan Bendahara.",
		);
		expect(pendingApprovalNotice([])).toBe("Diajukan untuk persetujuan.");
		expect(pendingApprovalNotice([], "Permintaan hapus diajukan.")).toBe(
			"Permintaan hapus diajukan.",
		);
	});
});
