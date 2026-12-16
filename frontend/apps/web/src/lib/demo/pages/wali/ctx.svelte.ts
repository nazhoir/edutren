// Konteks persona wali (Hendra Wijaya). Anak terdaftar per lembaga: Rizky di SMA, Pondok, dan Madrasah
// Diniyah; Nadia di SMA, Fajar di SMP. Pilihan berlaku per pendaftaran (anak + lembaga) di semua halaman
// portal wali dan disimpan.
import type { InstitutionCategory } from "@postren/i18n-terms";
import type { Row } from "../../core/types";
import { db } from "../../data/db.svelte";
import { UNITS, unitCategory, unitInfo } from "../../data/units";
import { demo } from "../../state/demo.svelte";

const UNIT_ORDER = new Map(UNITS.map((u, i) => [u.id, i]));

class WaliState {
	/** Semua pendaftaran anak; pendaftaran satu anak berdampingan, urut lembaga. */
	children(): Row[] {
		const ids = new Set(db.where("core_guardianships", (g) => g.guardian_person_id === db.persona.guardianPersonId).map((g) => String(g.student_id)));
		const rows = db.where("mod_students", (s) => ids.has(s.id));
		const firstSeen = new Map<string, number>();
		rows.forEach((r, i) => {
			if (!firstSeen.has(String(r.person_id))) firstSeen.set(String(r.person_id), i);
		});
		return rows.sort((a, b) => (firstSeen.get(String(a.person_id)) ?? 0) - (firstSeen.get(String(b.person_id)) ?? 0) || (UNIT_ORDER.get(String(a.scope_id)) ?? 9) - (UNIT_ORDER.get(String(b.scope_id)) ?? 9));
	}

	get current(): Row | undefined {
		const list = this.children();
		const unit = demo.activeUnitFor("wali");
		const inUnit = list.filter((c) => c.scope_id === unit);
		const pool = inUnit.length ? inUnit : list;
		return pool.find((c) => c.id === demo.waliChildId) ?? pool[0];
	}

	get currentId(): string {
		return this.current?.id ?? db.persona.studentId;
	}

	get unitId(): string {
		return String(this.current?.scope_id ?? "unit-sma");
	}

	get category(): InstitutionCategory {
		return unitCategory(this.unitId);
	}

	get firstName(): string {
		return String(this.current?.full_name ?? "").split(" ")[0] ?? "";
	}

	unitShort(child: Row): string {
		return unitInfo(String(child.scope_id))?.short ?? "";
	}

	select(child: Row): void {
		demo.waliChildId = child.id;
		demo.waliUnitId = String(child.scope_id);
		demo.persist();
	}
}

export const wali = new WaliState();
