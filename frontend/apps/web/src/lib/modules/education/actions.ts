// Row actions for the tables of the education modules. `app/actions.ts` decides which ones show.
import {
	decision,
	isBlank,
	reason,
	statusFieldOf,
	today,
} from "../../app/actionFields";
import type { RowAction } from "../../app/actions";
import { NEXT_STUDENT_STEPS, stepsFrom } from "../transferSteps";

const nextTransferSteps = stepsFrom(NEXT_STUDENT_STEPS);

export const EDUCATION_ACTIONS: Record<string, RowAction[]> = {
	ind_pkl_placements: [
		{
			table: "ind_pkl_placements",
			key: "journals",
			label: "Catat jurnal",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/industry/placements/{id}/journals",
			},
			fields: [
				{
					name: "journal_date",
					label: "Tanggal",
					kind: "date",
					required: true,
					initial: today,
				},
				{
					name: "activity",
					label: "Kegiatan",
					kind: "textarea",
					required: true,
				},
				{
					name: "photo_key",
					label: "Foto kegiatan",
					kind: "file",
					accept: "image/*",
					required: false,
				},
			],
		},
	],
	rpt_cards: [
		{
			table: "rpt_cards",
			key: "publish",
			label: "Terbitkan",
			statusAction: true,
			tone: "primary",
			confirm:
				"Siswa dan walinya bisa melihat dan mencetak rapor ini dari portal.",
			successMessage: "Rapor terbit.",
			statusColumn: "status",
			from: ["DRAFT"],
			fields: [],
			toBody: () => ({ body: { status: "PUBLISHED" } }),
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/status",
			},
		},
		{
			table: "rpt_cards",
			key: "withdraw",
			label: "Tarik kembali",
			statusAction: true,
			tone: "danger",
			confirm:
				"Rapor kembali menjadi draf dan hilang dari portal sampai diterbitkan lagi.",
			successMessage: "Rapor ditarik kembali.",
			statusColumn: "status",
			from: ["PUBLISHED"],
			fields: [],
			toBody: () => ({ body: { status: "DRAFT" } }),
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/status",
			},
		},
		{
			table: "rpt_cards",
			key: "dispensations",
			label: "Beri dispensasi",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "post",
				path: "/api/v1/academic/report-cards/{id}/dispensations",
			},
			fields: [
				reason("Alasan rapor boleh dibuka"),
				{
					name: "valid_until",
					label: "Berlaku sampai",
					kind: "date",
					required: false,
				},
			],
		},
	],
	// --- simple status flows (request statuses validated by the handler)
	edu_leave_permits: [
		{
			table: "edu_leave_permits",
			key: "status",
			label: "Putuskan izin",
			statusAction: true,
			tone: "primary",
			from: ["REQUESTED"],
			statusColumn: "status",
			fields: [statusFieldOf("status", "Keputusan", ["APPROVED", "REJECTED"])],
		},
		{
			table: "edu_leave_permits",
			key: "return",
			label: "Sudah kembali",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			confirm: "Santri sudah berada di asrama lagi.",
			statusColumn: "status",
			fields: [],
			request: {
				method: "post",
				path: "/api/v1/boarding/leave-permits/{id}/status",
			},
			toBody: () => ({ body: { status: "RETURNED" } }),
		},
	],
	edu_dorm_placements: [
		{
			table: "edu_dorm_placements",
			key: "checkout",
			label: "Check-out asrama",
			statusAction: true,
			tone: "danger",
			from: ["ACTIVE"],
			confirm: "Santri keluar dari asrama pada tanggal hari ini.",
			statusColumn: "status",
			fields: [],
		},
	],
	saf_discipline_points: [
		{
			table: "saf_discipline_points",
			key: "status",
			label: "Ubah penanganan",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status",
					["OPEN", "PROCESSED", "CLOSED"],
					(row) => row.status,
				),
				{
					name: "sanction",
					label: "Sanksi atau takzir",
					kind: "textarea",
					required: false,
					initial: (row) => row.sanction ?? "",
				},
			],
		},
		{
			table: "saf_discipline_points",
			key: "refer",
			label: "Rujuk ke BK",
			statusAction: false,
			tone: "neutral",
			confirm:
				"Catatan ini dikirim ke Bimbingan Konseling sebagai sesi baru. Satu catatan hanya bisa dirujuk sekali.",
			statusColumn: "status",
			fields: [],
			hideWhen: (row) => Boolean(row.referred_at),
		},
	],
	bk_sessions: [
		{
			table: "bk_sessions",
			key: "status",
			label: "Ubah status sesi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"REQUESTED",
					"SCHEDULED",
					"DONE",
					"CANCELLED",
				]),
			],
		},
	],
	bk_referrals: [
		{
			table: "bk_referrals",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Status rujukan diperbarui.",
			fields: [
				{
					...statusFieldOf(
						"status",
						"Status",
						["OPEN", "IN_PROGRESS", "CLOSED"],
						(row) => row.status,
					),
					options: [
						{ value: "OPEN", label: "Baru dirujuk" },
						{ value: "IN_PROGRESS", label: "Sedang ditangani" },
						{ value: "CLOSED", label: "Selesai" },
					],
				},
				{
					name: "outcome",
					label: "Hasil rujukan",
					kind: "textarea",
					required: false,
					hint: "Wajib diisi bila rujukan selesai.",
					initial: (row) => row.outcome ?? "",
				},
			],
			toBody: (values) =>
				values.status === "CLOSED" && isBlank(values.outcome)
					? { errors: { outcome: "Tulis hasil rujukan sebelum menutupnya." } }
					: { body: values },
		},
	],
	bk_behavior_contracts: [
		{
			table: "bk_behavior_contracts",
			key: "status",
			label: "Nilai kontrak",
			statusAction: true,
			tone: "primary",
			from: ["ACTIVE"],
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Kontrak sudah dinilai.",
			fields: [
				statusFieldOf("status", "Hasil kontrak", ["FULFILLED", "BROKEN"]),
			],
		},
		{
			table: "bk_behavior_contracts",
			key: "reopen",
			label: "Aktifkan lagi",
			statusAction: true,
			tone: "neutral",
			from: ["FULFILLED", "BROKEN"],
			confirm: "Penilaian kontrak dibatalkan dan isinya bisa diubah lagi.",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Kontrak aktif lagi.",
			request: {
				method: "post",
				path: "/api/v1/counseling/behavior-contracts/{id}/status",
			},
			fields: [],
			toBody: () => ({ body: { status: "ACTIVE" } }),
		},
	],
	bk_classical_services: [
		{
			table: "bk_classical_services",
			key: "status",
			label: "Catat pelaksanaan",
			statusAction: true,
			tone: "primary",
			from: ["PLANNED"],
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Layanan klasikal selesai dicatat.",
			fields: [
				{
					name: "evaluation_process",
					label: "Evaluasi proses",
					kind: "textarea",
					required: false,
					hint: "Bagaimana siswa mengikuti layanan.",
					initial: (row) => row.evaluation_process ?? "",
				},
				{
					name: "evaluation_result",
					label: "Evaluasi hasil",
					kind: "textarea",
					required: false,
					hint: "Apa yang berubah atau dipahami siswa.",
					initial: (row) => row.evaluation_result ?? "",
				},
			],
			toBody: (values) => ({ body: { ...values, status: "DONE" } }),
		},
		{
			table: "bk_classical_services",
			key: "reopen",
			label: "Batalkan pelaksanaan",
			statusAction: true,
			tone: "neutral",
			from: ["DONE"],
			confirm: "Layanan kembali berstatus direncanakan. Evaluasinya tetap ada.",
			statusColumn: "status",
			permission: "COUNSELING_WRITE",
			successMessage: "Layanan kembali direncanakan.",
			request: {
				method: "post",
				path: "/api/v1/counseling/classical-services/{id}/status",
			},
			fields: [],
			toBody: () => ({ body: { status: "PLANNED" } }),
		},
	],
	bk_cases: [
		{
			table: "bk_cases",
			key: "access",
			label: "Beri akses berkas",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			fields: [
				{
					name: "user_id",
					label: "Pengguna",
					kind: "entity",
					ref: "core_users",
					required: true,
					hint: "Orang ini dapat membaca berkas kasus sampai tanggal di bawah.",
				},
				{
					name: "expires_at",
					label: "Berlaku sampai",
					kind: "date",
					required: false,
				},
			],
			// The last day still counts, so access ends when that day does.
			toBody: ({ expires_at, ...body }) => ({
				body: {
					...body,
					expires_at: expires_at ? `${expires_at}T23:59:59+07:00` : null,
				},
			}),
		},
	],
	edu_study_groups: [
		{
			table: "edu_study_groups",
			key: "members",
			label: "Atur anggota",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: {
				method: "patch",
				path: "/api/v1/academic/study-groups/{id}/members",
			},
			dialog: () => import("./screens/academic/ClassMembers.svelte"),
			fields: [],
		},
	],
	edu_teaching_assignments: [
		{
			table: "edu_teaching_assignments",
			key: "roster",
			label: "Bagi siswa",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE"],
			statusColumn: "status",
			schedulerOnly: true,
			request: {
				method: "put",
				path: "/api/v1/academic/teaching-assignments/{id}/roster",
			},
			dialog: () => import("./screens/timetable/GroupRoster.svelte"),
			fields: [],
		},
	],
	cur_teaching_modules: [
		{
			table: "cur_teaching_modules",
			key: "submit",
			label: "Ajukan modul",
			statusAction: true,
			tone: "primary",
			from: ["DRAFT"],
			statusColumn: "status",
			fields: [],
		},
		{
			table: "cur_teaching_modules",
			key: "approve",
			label: "Setujui modul",
			statusAction: true,
			tone: "primary",
			from: ["SUBMITTED"],
			statusColumn: "status",
			fields: [],
		},
		{
			table: "cur_teaching_modules",
			key: "revise",
			label: "Kembalikan ke draf",
			statusAction: true,
			tone: "neutral",
			from: ["SUBMITTED", "APPROVED"],
			confirm:
				"Modul bisa diubah lagi. Setelah itu perlu diajukan dan disetujui ulang.",
			statusColumn: "status",
			fields: [],
		},
		{
			table: "cur_teaching_modules",
			key: "publish",
			label: "Terbitkan modul",
			statusAction: true,
			tone: "primary",
			from: ["APPROVED"],
			statusColumn: "status",
			fields: [
				{
					name: "course_id",
					label: "Kelas e-learning",
					kind: "entity",
					ref: "lms_courses",
					required: true,
				},
			],
		},
	],
	edu_academic_years: [
		{
			table: "edu_academic_years",
			key: "activate",
			label: "Aktifkan tahun ajaran",
			statusAction: true,
			tone: "primary",
			from: ["PLANNED", "ARCHIVED"],
			confirm:
				"Tahun ajaran aktif sebelumnya diarsipkan dan semester aktif milik tahun lain dinonaktifkan.",
			statusColumn: "status",
			fields: [],
		},
	],
	edu_academic_periods: [
		{
			table: "edu_academic_periods",
			key: "activate",
			label: "Aktifkan semester",
			statusAction: false,
			tone: "primary",
			confirm:
				"Semester aktif sebelumnya dinonaktifkan dan tahun ajarannya ikut menjadi aktif; seluruh layar akademik pindah ke semester ini.",
			statusColumn: "is_active",
			hideWhen: (row) => row.is_active === true,
			fields: [],
		},
	],
	stu_transfers: [
		{
			table: "stu_transfers",
			key: "status",
			label: "Ubah status mutasi",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				{
					...statusFieldOf(
						"status",
						"Status",
						[
							"SUBMITTED",
							"APPROVED",
							"REJECTED",
							"RECEIVED",
							"DONE",
							"CANCELLED",
						],
						(row) => nextTransferSteps(row)[0],
					),
					allowed: nextTransferSteps,
				},
			],
			hideWhen: (row) => nextTransferSteps(row).length === 0,
		},
		{
			table: "stu_transfers",
			key: "letter",
			label: "Cetak surat pindah",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "ACADEMIC_READ",
			request: { method: "get", path: "/api/v1/students/transfers/{id}/letter" },
			hideWhen: (row) =>
				row.kind === "IN" ||
				["REJECTED", "CANCELLED"].includes(String(row.status)),
			dialog: () => import("./screens/TransferLetter.svelte"),
			fields: [],
		},
	],
	ppdb_waves: [
		{
			table: "ppdb_waves",
			key: "status",
			label: "Buka atau tutup pendaftaran",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			successMessage: "Status gelombang diubah.",
			fields: [
				statusFieldOf("status", "Status", ["OPEN", "CLOSED"], (row) =>
					row.status === "OPEN" ? "CLOSED" : "OPEN",
				),
			],
		},
	],
	ppdb_applications: [
		{
			table: "ppdb_applications",
			key: "enroll",
			label: "Jadikan peserta didik",
			statusAction: true,
			tone: "primary",
			from: ["ACCEPTED", "ENROLLED"],
			statusColumn: "status",
			hideWhen: (row) => Boolean(row.enrolled_student_id),
			confirm:
				"Pendaftar masuk ke data peserta didik. Bila ia mendaftar lewat web, akunnya menjadi akun peserta didik.",
			successMessage: "Pendaftar sudah tercatat sebagai peserta didik.",
			fields: [
				{
					name: "study_group_id",
					label: "Kelas (opsional)",
					kind: "entity",
					ref: "edu_study_groups",
					required: false,
					hint: "Bisa diisi nanti di data peserta didik.",
				},
				{ name: "nis", label: "NIS (opsional)", kind: "text", required: false },
				{
					name: "nisn",
					label: "NISN (opsional)",
					kind: "text",
					required: false,
				},
			],
		},
	],
	mod_students: [
		{
			table: "mod_students",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE", "ON_LEAVE"],
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status baru",
					["ACTIVE", "ON_LEAVE", "TRANSFERRED_OUT", "GRADUATED", "DROPPED_OUT"],
					(row) => (row.status === "ON_LEAVE" ? "ACTIVE" : "ON_LEAVE"),
				),
				{
					name: "effective_on",
					label: "Tanggal berlaku",
					kind: "date",
					required: false,
					hint: "Kosongkan untuk hari ini.",
				},
				{
					name: "reason",
					label: "Alasan / tujuan",
					kind: "textarea",
					required: false,
					hint: "Wajib untuk mutasi keluar atau keluar.",
				},
			],
		},
	],
	pt_academic_leaves: [
		{
			table: "pt_academic_leaves",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			permission: "APPROVE",
			successMessage: "Keputusan cuti disimpan.",
			fields: [decision()],
		},
		{
			table: "pt_academic_leaves",
			key: "reopen",
			label: "Batalkan keputusan",
			statusAction: true,
			tone: "neutral",
			from: ["APPROVED", "REJECTED"],
			confirm:
				"Pengajuan kembali menunggu keputusan. Bila tadinya disetujui, status semester mahasiswa kembali aktif.",
			statusColumn: "status",
			permission: "APPROVE",
			successMessage: "Pengajuan cuti kembali menunggu keputusan.",
			request: {
				method: "post",
				path: "/api/v1/higher_ed/academic-leaves/{id}/decide",
			},
			fields: [],
			toBody: () => ({ body: { decision: "PENDING" } }),
		},
	],
	pst_halaqahs: [
		{
			table: "pst_halaqahs",
			key: "members",
			label: "Atur anggota",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "ACADEMIC_WRITE",
			request: {
				method: "patch",
				path: "/api/v1/boarding/halaqahs/{id}/members",
			},
			dialog: () => import("./screens/boarding/HalaqahMembers.svelte"),
			fields: [],
		},
	],
	saf_extracurriculars: [
		{
			table: "saf_extracurriculars",
			key: "grades",
			label: "Isi nilai",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			permission: "TEACHING_WRITE",
			request: {
				method: "post",
				path: "/api/v1/academic/extracurricular-grades/sheet",
			},
			writes: "rpt_extracurricular_grades",
			dialog: () => import("./screens/marks/ExtracurricularSheet.svelte"),
			fields: [],
		},
	],
	pt_krs_entries: [
		{
			table: "pt_krs_entries",
			key: "status",
			label: "Ubah status KRS",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", [
					"DRAFT",
					"SUBMITTED",
					"APPROVED",
					"REJECTED",
				]),
			],
		},
	],
	pt_mbkm_rpl_conversions: [
		{
			table: "pt_mbkm_rpl_conversions",
			key: "status",
			label: "Ubah status MBKM",
			statusAction: true,
			tone: "primary",
			statusColumn: "status",
			fields: [
				statusFieldOf("status", "Status", ["PROPOSED", "APPROVED", "REJECTED"]),
			],
		},
	],
	pt_theses: [
		{
			table: "pt_theses",
			key: "stage",
			label: "Pindahkan tahap",
			statusAction: true,
			tone: "primary",
			statusColumn: "stage",
			fields: [
				statusFieldOf(
					"status",
					"Tahap",
					["PROPOSAL", "SEMINAR", "DEFENSE", "REVISION", "GRADUATED"],
					(row) => row.stage,
				),
			],
		},
	],
};
