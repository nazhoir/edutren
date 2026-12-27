import type { ModuleUi } from "../types";
import { BK, NOT_COURSE } from "./common";

export const counseling: ModuleUi = {
	code: "counseling",
	label: "BK",
	icon: "heart",
	description:
		"Program BK (layanan dasar, peminatan, responsif, dukungan sistem), layanan klasikal, permintaan konseling, kasus & sesi rahasia, rujukan, asesmen, kontrak perilaku, kunjungan rumah, panggilan orang tua, dan laporan.",
	units: [...NOT_COURSE],
	views: [
		{
			key: "beranda",
			table: "bk_cases",
			label: "Beranda BK",
			singular: "Beranda",
			icon: "gauge",
			group: "Ringkasan",
			custom: "counseling/dashboard",
			...BK,
		},
		{
			key: "permintaan",
			table: "bk_requests",
			label: "Permintaan konseling",
			singular: "Permintaan",
			icon: "inbox",
			group: "Layanan responsif",
			columns: [
				"created_at",
				"student_id",
				"requested_by",
				"topic",
				"preferred_on",
				"status",
			],
			filters: ["status", "requested_by"],
			sort: { field: "created_at", dir: "desc" },
			...BK,
			sensitive:
				"Laporan perundungan anonim: identitas pelapor disembunyikan dari selain konselor.",
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				session_id: { label: "Sesi terjadwal" },
			},
		},
		{
			key: "kasus",
			table: "bk_cases",
			label: "Kasus",
			singular: "Kasus",
			icon: "folder-lock",
			group: "Layanan responsif",
			columns: [
				"student_id",
				"severity",
				"summary",
				"share_with_guardian",
				"status",
			],
			filters: ["status", "severity"],
			...BK,
			sensitive:
				"Data konseling rahasia: hanya konselor dan pemegang akses sementara. Setiap pembukaan tercatat di audit.",
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				counselor_user_id: {
					kind: "entity",
					ref: "core_users",
					label: "Konselor",
				},
			},
			children: [
				{
					table: "bk_sessions",
					fk: "case_id",
					label: "Sesi",
					columns: ["scheduled_at", "kind", "topic", "status"],
				},
				{
					table: "bk_case_access",
					fk: "case_id",
					label: "Akses sementara",
					columns: ["user_id", "granted_at", "expires_at"],
				},
			],
		},
		{
			key: "sesi",
			table: "bk_sessions",
			label: "Sesi konseling",
			singular: "Sesi",
			icon: "calendar",
			group: "Layanan responsif",
			columns: [
				"student_id",
				"kind",
				"field",
				"topic",
				"scheduled_at",
				"status",
			],
			filters: ["status", "kind", "field", "trigger_source"],
			...BK,
			sensitive:
				"Catatan sesi hanya terlihat konselor; wali hanya melihat bila dibagikan.",
			fields: {
				trigger_source: { label: "Sumber" },
				source_ref: { hidden: true, readonly: true },
				student_id: { kind: "person", ref: "mod_students" },
				counselor_employee_id: { kind: "person", ref: "mod_employees" },
				notes: { label: "Catatan rahasia konselor" },
				follow_up: { kind: "textarea", label: "Rencana tindak lanjut" },
			},
		},
		{
			key: "akses",
			table: "bk_case_access",
			label: "Akses kasus",
			singular: "Akses",
			hidden: true,
			...BK,
			fields: { user_id: { kind: "entity", ref: "core_users" } },
		},
		{
			key: "rujukan",
			table: "bk_referrals",
			label: "Alih tangan kasus",
			singular: "Rujukan",
			icon: "send",
			group: "Layanan responsif",
			columns: ["referred_on", "student_id", "kind", "referred_to", "status"],
			filters: ["status", "kind"],
			...BK,
			description:
				"Siswa yang ditangani pihak lain. Hasilnya dicatat saat rujukan selesai.",
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				kind: { label: "Dirujuk kepada" },
				referred_to: {
					label: "Nama orang atau lembaga",
					placeholder: "Contoh: Puskesmas Kauman",
				},
				referred_on: { initial: "CURRENT_DATE" },
				status: {
					options: [
						{ value: "OPEN", label: "Baru dirujuk" },
						{ value: "IN_PROGRESS", label: "Sedang ditangani" },
						{ value: "CLOSED", label: "Selesai" },
					],
				},
				outcome: { label: "Hasil rujukan" },
			},
			editBlocked: (r) =>
				r.status === "CLOSED"
					? "Rujukan yang sudah selesai tidak dapat diubah. Ubah statusnya dulu."
					: null,
			deleteBlocked: (r) =>
				r.status === "OPEN"
					? null
					: "Rujukan yang sudah ditindaklanjuti tidak dapat dihapus.",
			form: [
				{
					title: "Rujukan",
					fields: [
						"student_id",
						"referred_on",
						"kind",
						"referred_to",
						"reason",
					],
				},
			],
			createLabel: "Tambah rujukan",
		},
		{
			key: "kontrak",
			table: "bk_behavior_contracts",
			label: "Kontrak perilaku",
			singular: "Kontrak",
			icon: "file-signature",
			group: "Layanan responsif",
			columns: [
				"student_id",
				"agreed_on",
				"review_on",
				"commitments",
				"status",
			],
			filters: ["status"],
			...BK,
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				agreed_on: { initial: "CURRENT_DATE" },
				commitments: {
					kind: "textarea",
					label: "Isi kesepakatan",
					hint: "Tulis satu kesepakatan per baris.",
				},
			},
			editBlocked: (r) =>
				r.status === "ACTIVE"
					? null
					: "Kontrak yang sudah dinilai tidak dapat diubah. Aktifkan lagi dulu.",
			deleteBlocked: (r) =>
				r.status === "ACTIVE"
					? null
					: "Kontrak yang sudah dinilai tidak dapat dihapus.",
			createLabel: "Buat kontrak",
		},
		{
			key: "kunjungan-rumah",
			table: "bk_home_visits",
			label: "Kunjungan rumah",
			singular: "Kunjungan",
			icon: "home",
			group: "Layanan responsif",
			columns: ["visited_on", "student_id", "findings"],
			...BK,
			fields: { student_id: { kind: "person", ref: "mod_students" } },
		},
		{
			key: "panggilan",
			table: "bk_parent_summons",
			label: "Panggilan orang tua",
			singular: "Panggilan",
			icon: "megaphone",
			group: "Layanan responsif",
			columns: ["issued_on", "student_id", "level", "reason"],
			filters: ["level"],
			...BK,
			fields: { student_id: { kind: "person", ref: "mod_students" } },
		},
		{
			key: "program",
			table: "bk_programs",
			label: "Program BK",
			singular: "Program",
			icon: "clipboard",
			group: "Program & layanan dasar",
			columns: [
				"name",
				"component",
				"field",
				"target_group",
				"planned_hours",
				"status",
			],
			filters: ["component", "field", "status"],
			...BK,
			children: [
				{
					table: "bk_classical_services",
					fk: "program_id",
					label: "Layanan klasikal",
					columns: ["held_on", "study_group_id", "topic", "status"],
					create: true,
					edit: true,
					rowActions: true,
				},
			],
		},
		{
			key: "klasikal",
			table: "bk_classical_services",
			label: "Layanan klasikal",
			singular: "Layanan",
			icon: "users",
			group: "Program & layanan dasar",
			columns: [
				"held_on",
				"study_group_id",
				"topic",
				"method",
				"counselor_employee_id",
				"status",
			],
			filters: ["status", "method", "study_group_id"],
			sort: { field: "held_on", dir: "desc" },
			...BK,
			fields: {
				program_id: { label: "Program BK" },
				counselor_employee_id: {
					kind: "person",
					ref: "mod_employees",
					label: "Konselor",
					hint: "Kosongkan bila Anda sendiri yang memberi layanan.",
				},
				evaluation_process: { kind: "textarea", label: "Evaluasi proses" },
				evaluation_result: { kind: "textarea", label: "Evaluasi hasil" },
			},
			deleteBlocked: (r) =>
				r.status === "PLANNED"
					? null
					: "Layanan yang sudah terlaksana tidak dapat dihapus.",
			createLabel: "Rencanakan layanan",
		},
		{
			key: "asesmen",
			table: "bk_interest_assessments",
			label: "Asesmen (AUM, DCM, minat)",
			singular: "Asesmen",
			icon: "compass",
			group: "Program & layanan dasar",
			columns: ["student_id", "instrument", "assessed_on", "summary", "status"],
			filters: ["instrument", "status"],
			...BK,
			fields: {
				result: {
					kind: "pairs",
					label: "Hasil asesmen",
					hint: "Isi nama bidang di kiri dan nilainya di kanan.",
				},
				student_id: { kind: "person", ref: "mod_students" },
			},
		},
		{
			key: "anekdot",
			table: "bk_anecdotal_notes",
			label: "Catatan anekdot",
			singular: "Catatan",
			icon: "notebook",
			group: "Program & layanan dasar",
			columns: [
				"observed_on",
				"student_id",
				"observer_employee_id",
				"behavior",
			],
			...BK,
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				observed_on: { initial: "CURRENT_DATE" },
				situation: {
					kind: "textarea",
					hint: "Di mana, kapan, dan sedang apa.",
				},
				behavior: {
					kind: "textarea",
					hint: "Tulis yang terlihat, tanpa penilaian.",
				},
				observer_employee_id: {
					kind: "person",
					ref: "mod_employees",
					label: "Pengamat",
					hint: "Kosongkan bila Anda sendiri yang mengamati.",
				},
			},
			createLabel: "Tambah catatan",
		},
		{
			key: "laporan",
			table: "bk_sessions",
			label: "Laporan BK",
			singular: "Laporan",
			icon: "bar-chart",
			group: "Ringkasan",
			custom: "counseling/report",
			...BK,
		},
	],
};
