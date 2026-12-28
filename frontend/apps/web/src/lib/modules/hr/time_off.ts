import type { ModuleUi } from "../types";
import { LEAVE_TYPES } from "./common";

export const timeOff: ModuleUi = {
	code: "time_off",
	label: "Cuti",
	icon: "calendar-off",
	description:
		"Permohonan cuti pegawai, saldo cuti, persetujuan, dan pemicu guru pengganti.",
	views: [
		{
			key: "permohonan",
			table: "mod_leave_requests",
			label: "Permohonan cuti",
			singular: "Permohonan",
			icon: "calendar-off",
			columns: [
				"employee_id",
				"leave_type",
				"start_date",
				"end_date",
				"status",
			],
			filters: ["status", "leave_type"],
			search: ["reason"],
			sort: { field: "start_date", dir: "desc" },
			form: [
				{
					title: "Permohonan",
					description: "Cuti diajukan atas nama akun yang sedang dipakai.",
					fields: ["leave_type", "start_date", "end_date", "reason"],
				},
			],
			fields: {
				employee_id: { kind: "person", ref: "mod_employees" },
				leave_type: { kind: "select", options: LEAVE_TYPES },
			},
			read: "HR_READ",
			write: "SELF_SERVICE",
			editBlocked: (r) =>
				r.status !== "PENDING"
					? "Permohonan yang sudah diputuskan tidak dapat diubah."
					: null,
			createLabel: "Ajukan cuti",
		},
		{
			key: "kalender",
			table: "mod_leave_requests",
			label: "Kalender cuti",
			singular: "Kalender",
			icon: "calendar",
			custom: "time_off/calendar",
			read: "HR_READ",
		},
		{
			key: "saldo",
			table: "mod_time_off_balances",
			label: "Saldo cuti",
			singular: "Saldo",
			icon: "gauge",
			columns: [
				"employee_id",
				"leave_type",
				"period",
				"quota_days",
				"used_days",
			],
			filters: ["leave_type", "period"],
			read: "HR_READ",
			write: "HR_WRITE",
			fields: {
				leave_type: { kind: "select", options: LEAVE_TYPES },
				period: {
					label: "Tahun",
					placeholder: "2026",
					pattern: "^\\d{4}$",
					patternMessage: "Tulis tahun empat angka, misalnya 2026.",
				},
			},
		},
		{
			key: "pengganti",
			table: "mod_substitute_triggers",
			label: "Pemicu guru pengganti",
			singular: "Pemicu",
			icon: "repeat",
			columns: ["employee_id", "start_date", "end_date", "status"],
			filters: ["status"],
			readonly: true,
			read: "ACADEMIC_READ",
			write: "ACADEMIC_WRITE",
		},
	],
};
