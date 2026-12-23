import { FUNCTIONAL_ROLES } from "../core/functionalRoles";
import type { ModuleUi } from "./types";

export const GENDER = [
	{ value: "L", label: "Laki-laki" },
	{ value: "P", label: "Perempuan" },
];

/** K-62: distinguishes teachers from education personnel; required for new records. */
const GTK_TYPES = [
	{ value: "GURU", label: "Guru" },
	{ value: "TENDIK", label: "Tenaga kependidikan" },
];

const MARITAL = [
	{ value: "BELUM KAWIN", label: "Belum kawin" },
	{ value: "KAWIN", label: "Kawin" },
	{ value: "CERAI HIDUP", label: "Cerai hidup" },
	{ value: "CERAI MATI", label: "Cerai mati" },
];

/** Education history level; values must be recognized by the backend `education_level_kind`. */
const EDUCATION_LEVELS = [
	{ value: "SD/MI", label: "SD/MI" },
	{ value: "SMP/MTs", label: "SMP/MTs" },
	{ value: "SMA/SMK/MA", label: "SMA/SMK/MA" },
	{ value: "D3", label: "D3" },
	{ value: "S1", label: "S1" },
	{ value: "S2", label: "S2" },
	{ value: "S3", label: "S3" },
];

/** Stored in capitals; a balance only counts for requests of the same type. */
const LEAVE_TYPES = [
	"Cuti tahunan",
	"Cuti sakit",
	"Cuti melahirkan",
	"Izin keperluan keluarga",
	"Cuti besar",
].map((label) => ({ value: label.toUpperCase(), label }));

export const HR_MODULES: ModuleUi[] = [
	{
		code: "employees",
		label: "GTK",
		icon: "users",
		description:
			"Direktori GTK berbasis NIK & nomor induk yayasan, penugasan lintas lembaga, jabatan & tugas tambahan, mutasi, riwayat pendidikan, dan SK.",
		views: [
			{
				key: "pegawai",
				table: "mod_employees",
				label: "Pegawai",
				singular: "Pegawai",
				icon: "users",
				columns: [
					"full_name",
					"member_number",
					"gtk_type",
					"position",
					"employment_type",
					"gender",
					"status",
				],
				columnsBy: {
					HIGHER_ED: [
						"full_name",
						"member_number",
						"nidn",
						"functional_position",
						"position",
						"status",
					],
				},
				search: [
					"full_name",
					"nik",
					"nuptk",
					"position",
					"member_number",
					"nidn",
					"nidk",
					"nup",
				],
				filters: [
					"status",
					"employee_class",
					"workforce_category",
					"employment_status",
					"gender",
					"employment_type",
					"gtk_type",
				],
				sort: { field: "full_name", dir: "asc" },
				form: [
					{
						title: "Data orang (NIK)",
						description:
							"Cari NIK lebih dulu; bila sudah terdaftar, nama dan tanggal lahir terisi otomatis.",
						fields: [
							"nik",
							"full_name",
							"birth_place",
							"birth_date",
							"gender",
							"marital_status",
							"spouse_name",
						],
					},
					{
						title: "Kepegawaian",
						description:
							"Nomor induk pegawai lembaga terbit otomatis saat SK disetujui; NIY yayasan tetap bila orang yang sama bertugas di lembaga lain.",
						fields: [
							"gtk_type",
							"position",
							"employment_type",
							"member_number",
							"nip",
							"nuptk",
							"nidn",
							"nidk",
							"nup",
							"employee_class",
							"workforce_category",
							"employment_status",
							"functional_role",
							"functional_position",
							"education",
						],
					},
					{
						title: "Penempatan & tanggal",
						description:
							"Satminkal adalah unit induk tempat pegawai sehari-hari; penugasan lintas unit dicatat di tab Penugasan.",
						fields: [
							"satminkal_type",
							"satminkal_name",
							"started_on",
							"appointed_on",
						],
					},
					{ title: "Kontak", fields: ["phone", "email"] },
					{
						title: "Riwayat pendidikan",
						description:
							"BR-HR-01: minimal dua jenjang (SD/MI dan pendidikan terakhir). Nomor & berkas ijazah wajib untuk SLTA ke atas.",
						fields: [],
						repeater: {
							field: "educations",
							table: "mod_employee_educations",
							fields: [
								"level",
								"year_in",
								"year_out",
								"diploma_number",
								"diploma_key",
							],
							min: 2,
							addLabel: "Tambah jenjang",
							hint: "Isi minimal dua baris; tahun lulus wajib, tahun masuk wajib untuk D3/S1/S2/S3.",
						},
					},
				],
				fields: {
					nik: {
						kind: "text",
						pattern: "^\\d{16}$",
						patternMessage: "NIK harus 16 digit angka.",
						hint: "16 digit sesuai KTP.",
					},
					birth_place: { required: true },
					gender: { kind: "radio", required: true, options: GENDER },
					marital_status: { kind: "select", required: true, options: MARITAL },
					spouse_name: { hint: "Wajib bila status kawin." },
					gtk_type: {
						kind: "radio",
						required: true,
						options: GTK_TYPES,
						label: "Jenis GTK",
						hint: "Guru mengajar; tenaga kependidikan mendukung administrasi, laboratorium, perpustakaan, atau layanan lain.",
					},
					position: { label: "Jabatan / tugas" },
					education: { label: "Pendidikan terakhir" },
					employee_class: {
						kind: "select",
						label: "Jenis pegawai",
						options: [
							{ value: "YAYASAN", label: "Yayasan" },
							{ value: "SATUAN_PENDIDIKAN", label: "Satuan pendidikan" },
							{ value: "PERGURUAN_TINGGI", label: "Perguruan tinggi" },
							{ value: "LAINNYA", label: "Lainnya" },
						],
						hint: "Berbeda dari kategori tenaga kerja dan status kepegawaian.",
					},
					workforce_category: {
						kind: "select",
						label: "Kategori tenaga kerja",
						options: [
							{ value: "PENDIDIK", label: "Pendidik" },
							{ value: "TENAGA_KEPENDIDIKAN", label: "Tenaga kependidikan" },
						],
					},
					employment_status: {
						kind: "select",
						label: "Status kepegawaian",
						options: [
							{ value: "GTY", label: "GTY" },
							{ value: "PTY", label: "PTY" },
							{ value: "GTT", label: "GTT" },
							{ value: "PTT", label: "PTT" },
							{ value: "DPK", label: "DPK" },
							{ value: "DIPERKERJAKAN", label: "Dipekerjakan" },
							{ value: "PNS", label: "PNS" },
							{ value: "PPPK", label: "PPPK" },
							{ value: "HONORER", label: "Honorer" },
							{ value: "KONTRAK", label: "Kontrak" },
							{ value: "MAGANG", label: "Magang" },
							{ value: "LAINNYA", label: "Lainnya" },
						],
						hint: "Master status kepegawaian per ruang kerja.",
					},
					functional_role: {
						kind: "text",
						label: "Peran fungsional",
						options: FUNCTIONAL_ROLES,
						hint: "Pilih dari daftar, atau tulis nama peran lain.",
					},
					started_on: { kind: "date", label: "Mulai bekerja" },
					appointed_on: { kind: "date", label: "Tanggal penetapan" },
					satminkal_type: {
						kind: "select",
						label: "Jenis Satminkal",
						options: [
							{ value: "FOUNDATION", label: "Yayasan" },
							{ value: "INSTITUTION", label: "Lembaga" },
							{ value: "EXTERNAL", label: "Instansi eksternal" },
						],
					},
					satminkal_name: { label: "Nama Satminkal" },
					// The Satminkal id is filled through the `/org-units` picker on the step-by-step add
					// page; the generic form must not ask for a raw UUID.
					satminkal_id: { hidden: true },
					nidk: { label: "NIDK" },
					nup: { label: "NUP" },
				},
				read: "HR_READ",
				write: "HR_WRITE",
				archivable: true,
				deleteBlocked: () =>
					"Pegawai tidak dihapus; gunakan Nonaktifkan, Pensiunkan, atau Berhentikan.",
				sensitive: "NIK dan data keluarga hanya untuk peran SDM dan admin.",
				children: [
					{
						table: "hr_position_assignments",
						fk: "employee_id",
						label: "Jabatan",
						columns: ["position_id", "sk_number", "starts_on", "status"],
						create: true,
					},
					{
						table: "edu_teaching_assignments",
						fk: "employee_id",
						label: "Penugasan mengajar",
						columns: ["subject_id", "study_group_id", "weekly_hours"],
					},
					{
						table: "hr_transfers",
						fk: "employee_id",
						label: "Mutasi",
						columns: ["kind", "to_unit_id", "effective_on", "status"],
					},
					{
						table: "mod_employee_educations",
						fk: "employee_id",
						label: "Riwayat pendidikan",
						columns: [
							"level",
							"year_in",
							"year_out",
							"diploma_number",
							"diploma_key",
						],
						create: true,
					},
				],
				detailPath: "/employees/{id}",
				createPath: "/employees/new",
				createLabel: "Tambah pegawai",
			},
			{
				key: "lintas-lembaga",
				table: "mod_employees",
				label: "Penugasan lintas lembaga",
				singular: "Penugasan",
				icon: "repeat",
				custom: "employees/multi-unit",
				read: "HR_READ",
				write: "HR_WRITE",
			},
			{
				key: "jabatan",
				table: "hr_positions",
				label: "Jabatan & tugas tambahan",
				singular: "Jabatan",
				icon: "award",
				description:
					"Jabatan struktural, fungsional, dan tugas tambahan (mis. wakasek, kepala lab, kepala perpustakaan). Wali kelas diatur di Penempatan rombel; jabatan mengajar diatur di Penjadwalan mapel, bukan di sini.",
				columns: ["name", "kind", "level", "equivalent_hours", "status"],
				filters: ["kind", "level", "status"],
				search: ["name"],
				read: "HR_READ",
				write: "HR_WRITE",
				fields: {
					equivalent_hours: {
						label: "Ekuivalen JP",
						hint: "Tugas tambahan diakui setara jam mengajar (mis. wakasek 12 JP).",
					},
				},
				children: [
					{
						table: "hr_position_assignments",
						fk: "position_id",
						label: "Pemangku",
						columns: ["employee_id", "sk_number", "starts_on", "status"],
						create: true,
					},
				],
			},
			{
				key: "penugasan-jabatan",
				table: "hr_position_assignments",
				label: "Pemangku jabatan",
				singular: "Penugasan jabatan",
				icon: "id-card",
				description:
					"Pemangku jabatan struktural/fungsional/tugas tambahan. Penugasan wali kelas dicatat di Penempatan rombel dan penugasan mengajar di Penjadwalan mapel.",

				columns: [
					"employee_id",
					"position_id",
					"sk_number",
					"starts_on",
					"ends_on",
					"status",
				],
				filters: ["position_id", "status"],
				read: "HR_READ",
				write: "HR_WRITE",
				fields: {
					employee_id: { kind: "person", ref: "mod_employees" },
					assignment_kind: { label: "Jenis penugasan" },
					tmt: { label: "TMT" },
					// The polymorphic `unit_id` follows `unit_type` (foundation/institution/work unit),
					// so it cannot be represented by one entity picker. The unit is filled from the employee
					// detail page, which shows choices per unit type.
					unit_id: { hidden: true },
				},
				form: [
					{
						title: "Pemangku jabatan",
						fields: [
							"employee_id",
							"position_id",
							"assignment_kind",
							"sk_number",
						],
					},
					{
						title: "Masa tugas",
						fields: [
							"starts_on",
							"ends_on",
							"tmt",
							"decided_on",
							"status",
							"notes",
						],
					},
				],
				createLabel: "Tetapkan jabatan",
			},
			{
				key: "mutasi",
				table: "hr_transfers",
				label: "Mutasi & tugas tambahan antar lembaga",
				singular: "Mutasi pegawai",
				icon: "send",
				columns: [
					"employee_id",
					"kind",
					"from_unit_id",
					"to_unit_id",
					"position_label",
					"effective_on",
					"status",
				],
				filters: ["status", "kind", "to_unit_id"],
				read: "HR_READ",
				write: "HR_WRITE",
				fields: {
					employee_id: { kind: "person", ref: "mod_employees" },
					from_unit_id: {
						kind: "entity",
						ref: "core_institutions",
						label: "Dari lembaga",
					},
					to_unit_id: {
						kind: "entity",
						ref: "core_institutions",
						label: "Ke lembaga",
					},
					position_label: { label: "Tugas di lembaga tujuan" },
				},
				createLabel: "Ajukan mutasi",
			},
			{
				key: "pendidikan",
				table: "mod_employee_educations",
				label: "Riwayat pendidikan",
				singular: "Pendidikan",
				hidden: true,
				read: "HR_READ",
				write: "HR_WRITE",
				fields: {
					level: {
						kind: "select",
						label: "Jenjang",
						required: true,
						options: EDUCATION_LEVELS,
					},
					year_in: { kind: "number", label: "Tahun masuk" },
					year_out: { kind: "number", label: "Tahun lulus" },
					diploma_number: { label: "Nomor ijazah" },
					diploma_key: {
						kind: "file",
						purpose: "EMPLOYEE_DOCUMENT",
						accept: "application/pdf,image/*",
						label: "Scan ijazah",
					},
				},
			},
		],
	},
	{
		code: "appraisals",
		label: "Penilaian Kinerja",
		icon: "award",
		description:
			"Siklus penilaian kinerja guru (PKG), skor KPI, dan catatan supervisi.",
		views: [
			{
				key: "siklus",
				table: "mod_appraisal_cycles",
				label: "Siklus penilaian",
				singular: "Siklus",
				icon: "calendar",
				columns: ["name", "period", "status"],
				filters: ["status"],
				read: "HR_READ",
				write: "HR_WRITE",
				children: [
					{
						table: "mod_appraisals",
						fk: "cycle_id",
						label: "Penilaian",
						columns: ["employee_id", "kpi_score", "status"],
					},
				],
			},
			{
				key: "penilaian",
				table: "mod_appraisals",
				label: "Penilaian",
				singular: "Penilaian",
				icon: "award",
				columns: [
					"employee_id",
					"cycle_id",
					"kpi_score",
					"supervision_note",
					"status",
				],
				filters: ["status", "cycle_id"],
				fields: {
					employee_id: { kind: "person", ref: "mod_employees" },
					kpi_score: { min: 0, max: 100 },
				},
				read: "HR_READ",
				write: "HR_WRITE",
				editBlocked: (r) =>
					r.status === "FINAL" ? "Penilaian final terkunci." : null,
			},
		],
	},
	{
		code: "payroll",
		label: "Penggajian",
		icon: "banknote",
		description:
			"Periode gaji dengan cutoff, slip per pegawai (jam mengajar, pengganti, klaim, BPJS, PPh 21).",
		views: [
			{
				key: "periode",
				table: "mod_payroll_runs",
				label: "Periode gaji",
				singular: "Periode",
				icon: "calendar",
				columns: ["period", "cutoff_date", "status"],
				filters: ["status"],
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				custom: undefined,
				detailPanel: "payroll/run-summary",
				children: [
					{
						table: "mod_payslips",
						fk: "run_id",
						label: "Slip gaji",
						columns: ["employee_id", "gross_minor", "pph21_minor", "net_minor"],
						rowActions: true,
					},
				],
				editBlocked: (r) =>
					r.status === "POSTED" ? "Periode terposting terkunci." : null,
				createLabel: "Buka periode",
			},
			{
				key: "slip",
				table: "mod_payslips",
				label: "Slip gaji",
				singular: "Slip gaji",
				icon: "file-text",
				columns: [
					"employee_id",
					"run_id",
					"base_minor",
					"teaching_hours",
					"gross_minor",
					"pph21_minor",
					"net_minor",
				],
				filters: ["run_id"],
				read: "FINANCE_READ",
				write: "FINANCE_WRITE",
				sensitive:
					"Data gaji bersifat rahasia; hanya keuangan dan pegawai ybs.",
				editBlocked: (r) => (r.run_id ? null : null),
				detailPanel: "payroll/payslip",
				readonly: true,
			},
			{
				key: "tarif",
				table: "mod_payroll_rate_configs",
				label: "Tarif honor & potongan",
				description:
					"Dasar hitungan slip gaji. Buat tarif baru setiap kali nilainya berubah; slip lama tetap memakai tarif lamanya.",
				singular: "Tarif",
				icon: "banknote",
				columns: [
					"effective_from",
					"effective_to",
					"source",
					"teaching_rate_minor",
					"substitute_rate_minor",
				],
				sort: { field: "effective_from", dir: "desc" },
				read: "FINANCE_READ",
				write: "MANAGE",
				form: [
					{
						title: "Masa berlaku",
						fields: ["effective_from", "effective_to", "source"],
					},
					{
						title: "Honor per jam",
						fields: ["teaching_rate_minor", "substitute_rate_minor"],
					},
					{
						title: "BPJS Kesehatan",
						fields: [
							"bpjs_kesehatan_employee_bp",
							"bpjs_kesehatan_employer_bp",
							"bpjs_kesehatan_cap_minor",
						],
					},
					{
						title: "BPJS Ketenagakerjaan",
						fields: [
							"bpjs_jht_employee_bp",
							"bpjs_jht_employer_bp",
							"bpjs_jp_employee_bp",
							"bpjs_jp_employer_bp",
							"bpjs_jp_cap_minor",
							"bpjs_jkk_employer_bp",
							"bpjs_jkm_employer_bp",
						],
					},
					{ title: "PPh 21", fields: ["default_ter_category"] },
					{
						title: "Tabel tarif efektif (TER)",
						description:
							"Salin dari tabel TER yang berlaku. Tanpa tabel ini, PPh 21 pada slip bernilai 0.",
						fields: [],
						repeater: {
							field: "ter_brackets",
							table: "mod_payroll_ter_brackets",
							fields: ["category", "lower_minor", "upper_minor", "rate_bp"],
							addLabel: "Tambah lapisan",
						},
					},
				],
				fields: {
					effective_from: { label: "Berlaku mulai" },
					effective_to: {
						label: "Sampai",
						hint: "Kosongkan bila belum ada batasnya.",
					},
					source: {
						label: "Dasar aturan",
						placeholder: "Mis. SK Yayasan tentang honor guru",
					},
					teaching_rate_minor: { label: "Mengajar" },
					substitute_rate_minor: { label: "Menggantikan guru lain" },
					default_ter_category: {
						label: "Kategori TER bawaan",
						hint: "Dipakai untuk pegawai yang kategorinya belum diisi.",
					},
				},
				children: [
					{
						table: "mod_payroll_ter_brackets",
						fk: "config_id",
						from: "brackets",
						label: "Tabel TER",
						columns: ["category", "lower_minor", "upper_minor", "rate_bp"],
					},
				],
				createLabel: "Buat tarif",
			},
		],
	},
	{
		code: "recruitment",
		label: "Rekrutmen",
		icon: "user-plus",
		description:
			"Lowongan dan pelamar: seleksi berkas, wawancara, penawaran, konversi menjadi pegawai.",
		views: [
			{
				key: "pipeline",
				table: "mod_applicants",
				label: "Pipeline",
				singular: "Pelamar",
				icon: "kanban",
				custom: "recruitment/pipeline",
				read: "HR_READ",
				write: "HR_WRITE",
			},
			{
				key: "pelamar",
				table: "mod_applicants",
				label: "Pelamar",
				singular: "Pelamar",
				icon: "user-plus",
				columns: ["full_name", "position", "source", "created_at", "stage"],
				search: ["full_name", "email", "position"],
				filters: ["stage", "position"],
				form: [
					{
						title: "Identitas",
						fields: [
							"nik",
							"full_name",
							"birth_place",
							"birth_date",
							"gender",
							"marital_status",
							"spouse_name",
						],
					},
					{
						title: "Lamaran",
						fields: ["position", "source", "email", "phone"],
					},
					{
						title: "Pendidikan & berkas",
						fields: [
							"highest_education",
							"diploma_number",
							"diploma_key",
							"sd_diploma_key",
						],
					},
				],
				fields: {
					marital_status: { kind: "select", options: MARITAL },
					gender: { kind: "radio", options: GENDER },
					diploma_key: {
						kind: "file",
						purpose: "APPLICANT_ATTACHMENT",
						accept: "application/pdf",
					},
					sd_diploma_key: {
						kind: "file",
						purpose: "APPLICANT_ATTACHMENT",
						accept: "application/pdf",
						label: "Ijazah SD",
					},
				},
				read: "HR_READ",
				write: "HR_WRITE",
				sensitive: "Data pelamar (NIK, kontak) hanya untuk SDM.",
				createLabel: "Tambah pelamar",
			},
		],
	},
	{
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
	},
];
