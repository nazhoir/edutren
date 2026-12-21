// Cross-module extension slots: tabs on detail pages filled by other modules.
// Entries only show when their module is installed and the user is permitted; empty slots do not show.
import type { Permission } from "../shared/core/index";
import type { ChildConfig } from "../shared/modules/index";

/** Slot entry: a list of rows from another module's table that point at the parent row. */
export interface DetailSlot extends ChildConfig {
	requires_module: string;
	permission?: Permission;
}

/** Detail slots already used by the renderer (`RecordDetail`). */
export const DETAIL_SLOT_NAMES = [
	"student.detail.tabs",
	"person.profile.sections",
] as const;

/** Parent table → slots that may fill its detail tabs. */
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
	/** Effective permissions from `/auth/me`; empty means not loaded yet (optimistic UI). */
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
