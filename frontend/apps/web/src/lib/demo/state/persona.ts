// Identitas aktif per area: akun admin menurut peran & lembaga, opsi switch lembaga dari penugasan
// (core_context_memberships), dan label penugasan guru/siswa.
import type { Row } from "../core/types";
import { db } from "../data/db.svelte";
import { membershipsOf } from "../data/scope";
import { ALL_UNITS, FOUNDATION, PERIOD_LABEL, UNITS, unitInfo } from "../data/units";
import { demo, STUDENT_PERSONAS } from "./demo.svelte";

export interface SwitchOption {
	value: string;
	label: string;
	sub: string;
	badge?: string;
}

/** Pemegang peran di lembaga aktif (keuangan/SDM/humas bertugas di tingkat yayasan). */
export function adminUser(role: string = demo.adminRole, unit: string = demo.activeUnitId): Row | undefined {
	const holders = db.where("core_users", (u) => u.role_code === role && u.status === "ACTIVE");
	const memberships = db.all("core_context_memberships");
	const fits = (u: Row) => memberships.some((m) => m.user_id === u.id && m.is_active === true && (m.scope_type === "FOUNDATION" || m.unit_id === unit));
	return holders.find(fits) ?? holders[0] ?? db.get("core_users", db.persona.adminUserId);
}

/** Opsi switch lembaga untuk akun staf: penugasan aktif; penugasan yayasan membuka semua lembaga. */
export function adminSwitchOptions(user: Row | undefined): SwitchOption[] {
	if (!user) return [];
	const memberships = membershipsOf(user.id);
	if (memberships.some((m) => m.scope_type === "FOUNDATION")) {
		const label = String(memberships.find((m) => m.scope_type === "FOUNDATION")?.position_label ?? "Akses yayasan");
		return [{ value: ALL_UNITS, label: "Semua lembaga", sub: FOUNDATION.name, badge: "Yayasan" }, ...UNITS.map((u) => ({ value: u.id, label: u.name, sub: label }))];
	}
	const seen = new Set<string>();
	const out: SwitchOption[] = [];
	for (const m of memberships) {
		const id = String(m.unit_id ?? "");
		if (!id || seen.has(id)) continue;
		seen.add(id);
		out.push({ value: id, label: unitInfo(id)?.name ?? id, sub: String(m.position_label ?? ""), badge: m.is_primary ? "Utama" : undefined });
	}
	return out;
}

/** Penugasan guru (satu akun, banyak lembaga). */
export function teacherSwitchOptions(): SwitchOption[] {
	const user = db.persona.teacherUserId;
	return membershipsOf(user)
		.filter((m) => m.scope_type === "INSTITUTION" && m.unit_id && db.persona.teacherEmployeeIds[String(m.unit_id)])
		.map((m) => ({ value: String(m.unit_id), label: unitInfo(String(m.unit_id))?.name ?? String(m.unit_id), sub: String(m.position_label ?? ""), badge: m.is_primary ? "Utama" : undefined }));
}

/** Lembaga persona siswa aktif (Rizky: SMA & Pondok). */
export function studentSwitchOptions(): SwitchOption[] {
	const persona = STUDENT_PERSONAS.find((p) => p.key === demo.persona);
	return (persona?.units ?? []).map((unit) => {
		const row = db.get("mod_students", db.persona.studentIds[`${demo.persona}:${unit}`]);
		return { value: unit, label: unitInfo(unit)?.name ?? unit, sub: `${String(row?.grade ?? "")} · ${String(row?.nis ?? "")}` };
	});
}

export function periodLabel(unit: string = demo.activeUnitId): string {
	if (unit === ALL_UNITS) return "Tahun ajaran 2026/2027";
	const period = db.get("edu_academic_periods", db.persona.periodIds[unit]);
	return String(period?.name ?? PERIOD_LABEL[unitInfo(unit)?.category ?? "FORMAL"]);
}

/** Nomor induk yayasan (NIY) orang di balik akun/baris. */
export function foundationNumber(personId: unknown): string | null {
	const p = db.get("core_persons", personId);
	return p?.foundation_number ? String(p.foundation_number) : null;
}
