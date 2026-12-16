// Status sesi demo: peran aktif, lembaga aktif per area, persona portal, modul aktif, notifikasi toast.
// Disimpan di localStorage (opsional) agar pilihan bertahan saat dimuat ulang.
import { page } from "$app/state";
import { getTerminology, type InstitutionCategory, type TerminologyDictionary } from "@postren/i18n-terms";
import { SvelteSet } from "svelte/reactivity";
import { grants, roleByCode, featureActions } from "../core/permissions";
import type { FeatureAction } from "../core/customRoles.svelte";
import type { Permission, Tone } from "../core/types";
import type { ViewConfig } from "../modules/types";
import { ALL_UNITS, unitCategory, unitInfo } from "../data/units";
import { ALL_MODULE_CODES } from "../modules/registry";

export type Area = "admin" | "guru" | "siswa" | "wali" | "publik";

/** Persona portal siswa: satu orang dapat terdaftar di lebih dari satu lembaga. */
export type StudentPersona = "rizky" | "fajar" | "zaki" | "dina";

export const STUDENT_PERSONAS: { key: StudentPersona; name: string; label: string; units: string[] }[] = [
	{ key: "rizky", name: "Rizky Ramadhan", label: "Siswa SMA X-1, santri pondok, PDF, SPM, dan MDT", units: ["unit-sma", "unit-ponpes", "unit-pdf", "unit-spm", "unit-madin"] },
	{ key: "fajar", name: "Fajar Wijaya", label: "Siswa SMP kelas VIII-A", units: ["unit-smp"] },
	{ key: "zaki", name: "Muhammad Zaki", label: "Mahasiswa PAI semester 3", units: ["unit-stai"] },
	{ key: "dina", name: "Dina Marlina", label: "Peserta kursus Operator Komputer", units: ["unit-lkp"] },
];

export interface Toast {
	id: number;
	tone: Tone;
	title: string;
	detail?: string;
}

const STORAGE_KEY = "postren-demo-v2";
const AREA_ROLE: Record<Area, string> = { admin: "INSTITUTION_ADMIN", guru: "TEACHER", siswa: "STUDENT", wali: "GUARDIAN", publik: "PPDB_APPLICANT" };

let toastSeq = 0;

/** Alias `?lembaga=` di URL (tautan langsung & uji SSR): sma, smp, pondok, stai, lkp, yayasan. */
const UNIT_ALIASES: Record<string, string> = { sma: "unit-sma", smp: "unit-smp", pondok: "unit-ponpes", ponpes: "unit-ponpes", pdf: "unit-pdf", spm: "unit-spm", madin: "unit-madin", mdt: "unit-madin", diniyah: "unit-madin", stai: "unit-stai", pt: "unit-stai", lkp: "unit-lkp", kursus: "unit-lkp", yayasan: ALL_UNITS, all: ALL_UNITS };

function urlParam(name: string): string | null {
	try {
		return page.url.searchParams.get(name);
	} catch {
		return null;
	}
}

/** Lembaga dari `?lembaga=` (null bila tidak ada/tidak dikenal). */
export function urlUnit(): string | null {
	const v = urlParam("lembaga");
	if (!v) return null;
	return UNIT_ALIASES[v] ?? (unitInfo(v) || v === ALL_UNITS ? v : null);
}

/** Persona siswa dari `?persona=` (null bila tidak ada/tidak dikenal). */
export function urlPersona(): StudentPersona | null {
	const v = urlParam("persona");
	return STUDENT_PERSONAS.some((p) => p.key === v) ? (v as StudentPersona) : null;
}

export function areaOf(path: string): Area {
	const seg = path.split("/")[2] ?? "";
	return seg === "guru" || seg === "siswa" || seg === "wali" || seg === "publik" ? seg : "admin";
}

class DemoState {
	/** true setelah aplikasi terpasang di peramban (bukan SSR/hidrasi). */
	ready = $state(false);
	adminRole = $state("INSTITUTION_ADMIN");
	/** Lembaga aktif panel admin; `all` = seluruh yayasan (Admin Yayasan). */
	unitId = $state("unit-sma");
	/** Penugasan aktif guru (satu orang, banyak lembaga). */
	guruUnitId = $state("unit-sma");
	studentPersona = $state<StudentPersona>("rizky");
	/** Lembaga aktif persona siswa (Rizky: SMA, Pondok, atau Madrasah Diniyah). */
	studentUnitId = $state("unit-sma");
	/** Portal wali: lembaga dan pendaftaran anak terpilih (anak bisa di SMA, SMP, dan Pondok sekaligus). */
	waliUnitId = $state("unit-sma");
	waliChildId = $state("");
	active = new SvelteSet<string>(ALL_MODULE_CODES);
	showTargets = $state(false);
	toasts = $state<Toast[]>([]);
	/** Latensi simulasi API (ms). */
	latency = $state(350);

	/** Area aktif diturunkan dari URL (/demo/<area>/…) agar aman untuk SSR. */
	get area(): Area {
		try {
			return areaOf(page.url.pathname);
		} catch {
			return "admin";
		}
	}

	/** Persona siswa aktif (parameter URL mengalahkan pilihan tersimpan). */
	get persona(): StudentPersona {
		return urlPersona() ?? this.studentPersona;
	}

	/** Lembaga aktif untuk area saat ini (wali: lembaga anak terpilih). */
	activeUnitFor(area: Area = this.area): string {
		const fromUrl = urlUnit();
		if (area === "admin") return fromUrl ?? this.unitId;
		if (area === "guru") return fromUrl && fromUrl !== ALL_UNITS ? fromUrl : this.guruUnitId;
		if (area === "siswa") {
			const units = STUDENT_PERSONAS.find((p) => p.key === this.persona)?.units ?? [];
			if (fromUrl && units.includes(fromUrl)) return fromUrl;
			return units.includes(this.studentUnitId) ? this.studentUnitId : (units[0] ?? "unit-sma");
		}
		if (area === "wali") return fromUrl && fromUrl !== ALL_UNITS ? fromUrl : this.waliUnitId;
		return "unit-sma";
	}

	/** Samakan status tersimpan dengan parameter URL (dipanggil setelah hidrasi). */
	syncFromUrl(): void {
		const unit = urlUnit();
		const persona = urlPersona();
		const area = this.area;
		if (persona && persona !== this.studentPersona) this.setStudentPersona(persona);
		if (unit) {
			if (area === "admin") this.unitId = unit;
			else if (area === "guru" && unit !== ALL_UNITS) this.guruUnitId = unit;
			else if (area === "siswa" && STUDENT_PERSONAS.find((p) => p.key === this.studentPersona)?.units.includes(unit)) this.studentUnitId = unit;
			else if (area === "wali" && unit !== ALL_UNITS && unit !== this.waliUnitId) {
				this.waliUnitId = unit;
				this.waliChildId = "";
			}
		}
		if (unit || persona) this.persist();
	}

	get activeUnitId(): string {
		return this.activeUnitFor();
	}

	/** Jenis lembaga aktif; tampilan seluruh yayasan memakai istilah sekolah formal. */
	get institution(): InstitutionCategory {
		const id = this.activeUnitId;
		return id === ALL_UNITS ? "FORMAL" : unitCategory(id);
	}

	/** Kalender tampilan lembaga aktif; yayasan memakai Masehi. */
	get calendar(): "MASEHI" | "HIJRI" {
		const id = this.activeUnitId;
		return id === ALL_UNITS ? "MASEHI" : (unitInfo(id)?.calendar ?? "MASEHI");
	}

	get unitName(): string {
		const id = this.activeUnitId;
		return id === ALL_UNITS ? "Semua lembaga" : (unitInfo(id)?.name ?? id);
	}

	get terms(): TerminologyDictionary {
		return getTerminology(this.institution);
	}

	roleFor(area: Area = this.area): string {
		return area === "admin" ? this.adminRole : AREA_ROLE[area];
	}

	get roleLabel(): string {
		return roleByCode(this.roleFor()).label;
	}

	/** Punya izin ini (atau salah satu dari larik izin)? */
	can(permission: Permission | Permission[], area: Area = this.area): boolean {
		const role = this.roleFor(area);
		return Array.isArray(permission) ? permission.some((p) => grants(role, p)) : grants(role, permission);
	}

	/** Akses fitur (lihat/tambah/ubah/hapus) untuk peran area ini. */
	canFeature(view: ViewConfig, action: FeatureAction, area: Area = this.area): boolean {
		return featureActions(this.roleFor(area), view).includes(action);
	}

	isActive(code: string): boolean {
		return this.active.has(code);
	}

	setStudentPersona(key: StudentPersona): void {
		this.studentPersona = key;
		const persona = STUDENT_PERSONAS.find((p) => p.key === key);
		this.studentUnitId = persona?.units[0] ?? "unit-sma";
		this.persist();
	}

	toast(title: string, tone: Tone = "success", detail?: string): void {
		const id = ++toastSeq;
		this.toasts = [...this.toasts, { id, tone, title, detail }];
		if (typeof window !== "undefined") window.setTimeout(() => this.dismiss(id), tone === "danger" ? 8000 : 4500);
	}

	dismiss(id: number): void {
		this.toasts = this.toasts.filter((t) => t.id !== id);
	}

	restore(): void {
		try {
			const raw = window.localStorage.getItem(STORAGE_KEY);
			if (!raw) return;
			const saved = JSON.parse(raw) as Partial<{ adminRole: string; unitId: string; guruUnitId: string; studentPersona: StudentPersona; studentUnitId: string; waliUnitId: string; waliChildId: string; inactive: string[]; showTargets: boolean }>;
			if (saved.adminRole) this.adminRole = saved.adminRole;
			if (saved.unitId && (saved.unitId === ALL_UNITS || unitInfo(saved.unitId))) this.unitId = saved.unitId;
			if (saved.guruUnitId && unitInfo(saved.guruUnitId)) this.guruUnitId = saved.guruUnitId;
			if (saved.studentPersona && STUDENT_PERSONAS.some((p) => p.key === saved.studentPersona)) this.studentPersona = saved.studentPersona;
			const persona = STUDENT_PERSONAS.find((p) => p.key === this.studentPersona);
			if (saved.studentUnitId && persona?.units.includes(saved.studentUnitId)) this.studentUnitId = saved.studentUnitId;
			else this.studentUnitId = persona?.units[0] ?? "unit-sma";
			if (saved.waliUnitId && unitInfo(saved.waliUnitId)) this.waliUnitId = saved.waliUnitId;
			if (typeof saved.waliChildId === "string") this.waliChildId = saved.waliChildId;
			if (typeof saved.showTargets === "boolean") this.showTargets = saved.showTargets;
			for (const code of saved.inactive ?? []) this.active.delete(code);
		} catch {
			// localStorage tidak tersedia (mode privat/pratinjau); pakai bawaan.
		}
	}

	persist(): void {
		try {
			const inactive = ALL_MODULE_CODES.filter((c) => !this.active.has(c));
			window.localStorage.setItem(
				STORAGE_KEY,
				JSON.stringify({ adminRole: this.adminRole, unitId: this.unitId, guruUnitId: this.guruUnitId, studentPersona: this.studentPersona, studentUnitId: this.studentUnitId, waliUnitId: this.waliUnitId, waliChildId: this.waliChildId, inactive, showTargets: this.showTargets }),
			);
		} catch {
			// abaikan
		}
	}

	resetPreferences(): void {
		this.adminRole = "INSTITUTION_ADMIN";
		this.unitId = "unit-sma";
		this.guruUnitId = "unit-sma";
		this.studentPersona = "rizky";
		this.studentUnitId = "unit-sma";
		this.waliUnitId = "unit-sma";
		this.waliChildId = "";
		this.showTargets = false;
		for (const code of ALL_MODULE_CODES) this.active.add(code);
		this.persist();
	}
}

export const demo = new DemoState();
