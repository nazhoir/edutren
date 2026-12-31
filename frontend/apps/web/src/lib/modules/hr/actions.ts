// Row actions for the tables of the hr modules. `app/actions.ts` decides which ones show.
import {
	decision,
	note,
	payslipFields,
	statusFieldOf,
} from "../../app/actionFields";
import type { RowAction } from "../../app/actions";
import { NEXT_EMPLOYEE_STEPS, stepsFrom } from "../transferSteps";

const nextTransferSteps = stepsFrom(NEXT_EMPLOYEE_STEPS);

export const HR_ACTIONS: Record<string, RowAction[]> = {
	mod_leave_requests: [
		{
			table: "mod_leave_requests",
			key: "decide",
			label: "Putuskan",
			statusAction: true,
			tone: "primary",
			from: ["PENDING"],
			statusColumn: "status",
			fields: [decision(), note()],
		},
	],
	mod_payroll_runs: [
		{
			table: "mod_payroll_runs",
			key: "calculate",
			label: "Hitung gaji",
			statusAction: true,
			from: ["DRAFT"],
			tone: "primary",
			statusColumn: "status",
			confirm:
				"Slip dibuat untuk semua pegawai aktif yang belum punya slip di periode ini, dari gaji pokok, jam mengajar, dan tarif yang berlaku.",
			request: {
				method: "post",
				path: "/api/v1/payroll/runs/{id}/calculate",
			},
			fields: [],
		},
		{
			table: "mod_payroll_runs",
			key: "payslips",
			label: "Tambah slip",
			statusAction: true,
			from: ["DRAFT"],
			tone: "neutral",
			statusColumn: "status",
			request: { method: "post", path: "/api/v1/payroll/runs/{id}/payslips" },
			fields: [
				{
					name: "employee_id",
					label: "Pegawai",
					kind: "person",
					ref: "mod_employees",
					required: true,
				},
				...payslipFields(),
			],
		},
		{
			table: "mod_payroll_runs",
			key: "post",
			label: "Posting gaji",
			statusAction: true,
			from: ["DRAFT"],
			tone: "danger",
			statusColumn: "status",
			confirm:
				"Slip terkunci dan jurnal gaji dibuat. Periksa semua slip dulu, karena langkah ini tidak bisa dibatalkan.",
			request: { method: "post", path: "/api/v1/payroll/runs/{id}/post" },
			fields: [],
		},
	],
	mod_payslips: [
		{
			table: "mod_payslips",
			key: "edit",
			label: "Ubah slip",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			request: { method: "patch", path: "/api/v1/payroll/payslips/{id}" },
			// Posting locks every payslip of the run.
			hideWhen: (_, run) => run?.status === "POSTED",
			fields: payslipFields(true),
		},
	],
	hr_transfers: [
		{
			table: "hr_transfers",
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
						["SUBMITTED", "APPROVED", "REJECTED", "DONE"],
						(row) => nextTransferSteps(row)[0],
					),
					allowed: nextTransferSteps,
				},
			],
			hideWhen: (row) => nextTransferSteps(row).length === 0,
		},
	],
	mod_applicants: [
		{
			table: "mod_applicants",
			key: "stage",
			label: "Pindahkan tahap",
			statusAction: true,
			tone: "primary",
			statusColumn: "stage",
			fields: [
				statusFieldOf("stage", "Tahap", [
					"APPLIED",
					"SCREENING",
					"INTERVIEW",
					"OFFER",
					"HIRED",
					"REJECTED",
				], undefined, "mod_applicants"),
			],
		},
		{
			table: "mod_applicants",
			key: "convert",
			label: "Jadikan pegawai",
			statusAction: true,
			tone: "primary",
			from: ["HIRED"],
			confirm:
				"Data pelamar dikonversi menjadi pegawai aktif; NIK wajib sudah terisi.",
			statusColumn: "stage",
			fields: [],
		},
	],
	mod_employees: [
		{
			table: "mod_employees",
			key: "sk",
			label: "Catat Draf SK",
			statusAction: false,
			tone: "neutral",
			statusColumn: "status",
			steps: [
				"Catat draf SK: lengkapi tujuan, jenis, penerbit, dan judul SK. Nomor dan tanggal penetapan boleh diisi sekarang atau dilengkapi nanti.",
				"Persetujuan (bila berlaku): aktifkan opsi pengajuan persetujuan jika ruang kerja memerlukan tinjauan. Pada mode tata kelola MANAGED, SK Pengangkatan, Promosi, dan Pemberhentian otomatis masuk antrean persetujuan.",
				"Terbitkan SK: buka detail pegawai pada tab SK untuk melampirkan berkas, melengkapi nomor dan tanggal penetapan, lalu klik Terbitkan.",
			],
			detailLink: {
				label: "Buka detail & tab SK pegawai",
				href: (row) => `/employees/${encodeURIComponent(String(row.id ?? ""))}`,
			},
			successMessage:
				"Draf SK tersimpan. Buka halaman detail pegawai (tab SK) untuk melengkapi nomor/tanggal penetapan, mengunggah berkas, lalu menerbitkan SK.",
			fields: [
				{
					name: "purpose",
					label: "Tujuan SK",
					kind: "select",
					required: true,
					options: [
						{ value: "APPOINTMENT", label: "Pengangkatan" },
						{ value: "ASSIGNMENT", label: "Penugasan" },
						{ value: "TRANSFER", label: "Mutasi" },
						{ value: "PROMOTION", label: "Promosi" },
						{ value: "TERMINATION", label: "Pemberhentian" },
						{ value: "OTHER", label: "Lainnya" },
					],
					initial: () => "ASSIGNMENT",
				},
				{
					name: "decree_kind",
					label: "Jenis SK",
					kind: "select",
					required: true,
					options: [
						{ value: "SK_YAYASAN", label: "SK Yayasan" },
						{ value: "SK_LEMBAGA", label: "SK Lembaga" },
						{ value: "SK_PNS", label: "SK PNS" },
						{ value: "SK_KEMENAG", label: "SK Kemenag" },
						{ value: "SK_DINAS", label: "SK Dinas" },
						{ value: "SK_PT", label: "SK Perguruan Tinggi" },
						{ value: "LAINNYA", label: "Lainnya" },
					],
					initial: () => "SK_YAYASAN",
				},
				{
					name: "issuer_type",
					label: "Penerbit SK",
					kind: "select",
					required: true,
					options: [
						{ value: "FOUNDATION", label: "Yayasan" },
						{ value: "INSTITUTION", label: "Lembaga" },
						{ value: "EXTERNAL", label: "Instansi eksternal" },
					],
					initial: () => "FOUNDATION",
				},
				{
					name: "issuer_name",
					label: "Nama instansi penerbit",
					kind: "text",
					required: false,
					placeholder: "Contoh: Dinas Pendidikan Kab. Bandung",
					hint: "Wajib diisi jika penerbit adalah Instansi eksternal.",
				},
				{
					name: "title",
					label: "Judul SK",
					kind: "text",
					required: true,
					placeholder: "Contoh: SK Pengangkatan Guru Tetap 2026",
				},
				{
					name: "number",
					label: "Nomor SK",
					kind: "text",
					required: false,
					placeholder: "Contoh: 001/SK/YYS/2026",
					hint: "Boleh dikosongkan saat draf, wajib sebelum SK diterbitkan.",
				},
				{
					name: "issued_on",
					label: "Tanggal penetapan SK",
					kind: "date",
					required: false,
					hint: "Boleh dikosongkan saat draf, wajib sebelum SK diterbitkan.",
				},
				{
					name: "effective_on",
					label: "Berlaku sejak",
					kind: "date",
					required: false,
				},
				{
					name: "ends_on",
					label: "Berakhir",
					kind: "date",
					required: false,
					hint: "Kosongkan bila berlaku seterusnya.",
				},
				{
					name: "notes",
					label: "Catatan",
					kind: "textarea",
					required: false,
					placeholder: "Catatan tambahan (opsional).",
				},
				{
					name: "submit_for_approval",
					label: "Ajukan persetujuan setelah dicatat",
					kind: "switch",
					required: false,
					hint: "Bila aktif dan ruang kerja memakai mode MANAGED untuk SK Pengangkatan/Promosi/Pemberhentian, draf langsung dikirim ke antrean persetujuan.",
				},
			],
		},
		{
			table: "mod_employees",
			key: "status",
			label: "Ubah status",
			statusAction: true,
			tone: "neutral",
			from: ["ACTIVE", "INACTIVE"],
			statusColumn: "status",
			fields: [
				statusFieldOf(
					"status",
					"Status baru",
					["ACTIVE", "INACTIVE", "RETIRED", "TERMINATED"],
					(row) => (row.status === "INACTIVE" ? "ACTIVE" : "INACTIVE"),
				),
				{
					name: "reason",
					label: "Alasan / keterangan",
					kind: "textarea",
					required: false,
					hint: "Pegawai tidak dihapus; status menggantikan hapus.",
				},
			],
		},
	],
};
