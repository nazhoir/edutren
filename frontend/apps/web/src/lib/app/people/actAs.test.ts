import { describe, expect, test } from "bun:test";
import type { ManagedUser } from "@edutren/api-client";
import { accountsToOpen } from "./actAs";

const account = (user: string, role: string, active = true): ManagedUser => ({
	user_id: user,
	membership_id: `${user}-${role}`,
	full_name: user,
	role_code: role,
	is_active: active,
	has_pending_activation: !active,
});

describe("masuk sebagai", () => {
	test("offers every role of active accounts, students and guardians alike", () => {
		const { open, reason } = accountsToOpen(
			[account("citra", "STUDENT"), account("ibu", "GUARDIAN"), account("ibu", "TEACHER")],
			"admin",
		);
		expect(open.map((a) => a.membership_id)).toEqual([
			"citra-STUDENT",
			"ibu-GUARDIAN",
			"ibu-TEACHER",
		]);
		expect(reason).toBeNull();
	});

	test("leaves out administrators with all their roles, and oneself", () => {
		const { open, reason } = accountsToOpen(
			[account("kepala", "INSTITUTION_ADMIN"), account("kepala", "TEACHER")],
			"admin",
		);
		expect(open).toEqual([]);
		expect(reason).toContain("admin lain");
		expect(accountsToOpen([account("admin", "TEACHER")], "admin").reason).toContain(
			"Anda sendiri",
		);
	});

	test("says what to do when nobody activated the account", () => {
		expect(accountsToOpen([account("baru", "TEACHER", false)], "admin").reason).toContain(
			"belum diaktifkan",
		);
		expect(accountsToOpen([], "admin")).toEqual({ open: [], reason: null });
	});
});
