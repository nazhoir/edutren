// Slot ekstensi lintas modul: tab pada halaman detail yang diisi modul lain.
// Entri hanya tampil bila modulnya terpasang dan pengguna berizin; slot kosong tidak tampil.
import type { Permission } from "../shared/core/index";
import type { ChildConfig } from "../shared/modules/index";

/** Entri slot: daftar baris dari tabel modul lain yang menunjuk baris induk. */
export interface DetailSlot extends ChildConfig {
	requires_module: string;
	permission?: Permission;
}

/** Slot detail yang sudah dipakai renderer (`RecordDetail`). */
export const DETAIL_SLOT_NAMES = [
	"student.detail.tabs",
	"person.profile.sections",
] as const;

/** Tabel induk → slot yang boleh mengisi tab detailnya. */
export const SUBJECT_SLOTS: Record<string, string[]> = {
	mod_students: ["student.detail.tabs"],
	core_persons: ["person.profile.sections"],
};

export const SLOTS: Record<string, DetailSlot[]> = {
	"student.detail.tabs": [
		{
			label: "Bimbingan & konseling",
			table: "bk_sessions",
			fk: "student_id",
			requires_module: "counseling",
			permission: "COUNSELING_READ",
			columns: ["scheduled_at", "status", "trigger_source"],
		},
	],
	"person.profile.sections": [
		{
			label: "Data kepegawaian",
			table: "mod_employees",
			fk: "person_id",
			requires_module: "employees",
			permission: "HR_READ",
			columns: ["full_name", "status", "employment_type"],
		},
	],
};

export interface SlotContext {
	enabledModules: string[];
	/** Izin efektif dari `/auth/me`; kosong berarti belum dimuat (UI optimistis). */
	permissions: string[];
}

export function visibleSlots(name: string, ctx: SlotContext): DetailSlot[] {
	return (SLOTS[name] ?? []).filter((slot) => {
		if (!ctx.enabledModules.includes(slot.requires_module)) return false;
		if (
			slot.permission &&
			ctx.permissions.length > 0 &&
			!ctx.permissions.includes(slot.permission)
		) {
			return false;
		}
		return true;
	});
}

export function slotsForTable(table: string, ctx: SlotContext): DetailSlot[] {
	return (SUBJECT_SLOTS[table] ?? []).flatMap((name) =>
		visibleSlots(name, ctx),
	);
}
