// Values shared by the services module configurations.
import type { Permission } from "../../shared/core/types";

// New modules from the list of 64 modules (crates `mod-services` and `mod-integrations`).
// Add through the module endpoints (balance, stock, date, and transition validation lives on the
// server); edit/delete master data through the admin generic path.

export const ACADEMIC = {
	read: "ACADEMIC_READ",
	write: "ACADEMIC_WRITE",
} as const;
export const FINANCE = {
	read: "FINANCE_READ",
	write: "FINANCE_WRITE",
} as const;
export const STORE: { read: Permission[]; write: Permission } = {
	read: ["STORE_MANAGE", "FINANCE_READ"],
	write: "STORE_MANAGE",
};
export const ASSET = { read: "ASSET_MANAGE", write: "ASSET_MANAGE" } as const;
export const ADMIN = { read: "MANAGE", write: "MANAGE" } as const;
export const NOT_COURSE = [
	"FORMAL",
	"PESANTREN",
	"DINIYAH",
	"HIGHER_ED",
] as const;
export const SCHOOLS = ["FORMAL", "PESANTREN", "DINIYAH"] as const;
/** The events the server can send; the same list as `EVENTS` in `mod-services`. */
export const WEBHOOK_EVENTS = [
	{ value: "student.created", label: "Siswa baru dicatat" },
	{ value: "student.updated", label: "Data siswa berubah" },
	{ value: "invoice.created", label: "Tagihan dibuat" },
	{ value: "invoice.paid", label: "Tagihan dibayar" },
	{ value: "attendance.recorded", label: "Presensi dicatat" },
	{ value: "permit.approved", label: "Izin disetujui" },
];
