import { describe, expect, test } from "bun:test";
import { auditSubject } from "./auditSubject";

describe("auditSubject", () => {
	test("baris gateway menyebut modulnya", () => {
		const s = auditSubject("api:academic");
		expect(s.module).toBe("academic");
		expect(s.moduleLabel).not.toBe("Inti");
		expect(s.data).toBeNull();
	});
	test("nama tabel, dengan atau tanpa skema, menjadi nama layarnya", () => {
		const s = auditSubject("m_academic.edu_rooms");
		expect(s.module).toBe("academic");
		expect(s.data).toBe("Ruang");
		expect(auditSubject("edu_rooms")).toEqual(s);
	});
	test("tabel inti dan nilai kosong tetap terbaca", () => {
		expect(auditSubject("core_users").data).toBe("Pengguna");
		expect(auditSubject(null)).toEqual({
			module: "core",
			moduleLabel: "Inti",
			data: null,
		});
		expect(auditSubject("api:tidak-ada").module).toBe("core");
	});
});
