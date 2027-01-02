import type { FieldOverride } from "../../shared/core/types";
import type { ModuleUi } from "../types";
import { ACADEMIC, BOARDING_STATUS, GENDER, NOT_COURSE } from "./common";

const GUARDIAN_FIELDS: Record<string, FieldOverride> = {
	student_id: { kind: "person", ref: "mod_students", label: "Siswa" },
	relation: { kind: "radio", label: "Hubungan" },
	guardian_person_id: { hidden: true },
	nik: {
		label: "NIK",
		pattern: "^\\d{16}$",
		patternMessage: "NIK harus 16 digit angka.",
		hint: "16 angka sesuai KTP. Tanggal lahir dan jenis kelamin terisi sendiri dari nomor ini.",
	},
	birth_date: { label: "Tanggal lahir" },
	// A father is a man and a mother is a woman, so the server fills those in.
	gender: {
		kind: "radio",
		options: GENDER,
		showWhen: { field: "relation", in: ["WALI"] },
	},
	address_line: { kind: "textarea", label: "Alamat" },
	is_primary: {
		label: "Kontak utama",
		hint: "Satu siswa punya satu kontak utama; namanya tercetak di surat pindah.",
	},
};

export const students: ModuleUi = {
	code: "students",
	label: "Data Siswa",
	icon: "graduation",
	description:
		"Buku induk berbasis NIK dan nomor induk, status (cuti, mutasi, lulus), wali, SPMB/PMB, mutasi & pindah lembaga dalam yayasan.",
	views: [
		{
			key: "siswa",
			table: "mod_students",
			label: "Peserta didik",
			labels: {
				PESANTREN: "Santri",
				DINIYAH: "Santri",
				HIGHER_ED: "Mahasiswa",
				NON_FORMAL: "Peserta kursus",
			},
			singular: "Peserta didik",
			icon: "graduation",
			group: "Buku induk",
			columns: [
				"full_name",
				"nis",
				"nisn",
				"study_group_id",
				"gender",
				"status",
			],
			columnsBy: {
				PESANTREN: [
					"full_name",
					"nis",
					"study_group_id",
					"boarding_status",
					"gender",
					"status",
				],
				DINIYAH: ["full_name", "nis", "study_group_id", "gender", "status"],
				HIGHER_ED: [
					"full_name",
					"nis",
					"study_program_id",
					"entry_year",
					"advisor_employee_id",
					"status",
				],
				NON_FORMAL: ["full_name", "nis", "grade", "enrolled_on", "status"],
			},
			search: ["full_name", "nik", "nis", "nisn"],
			filters: ["status", "study_group_id", "gender"],
			sort: { field: "full_name", dir: "asc" },
			form: [
				{
					title: "Data orang (NIK)",
					description:
						"Cari NIK lebih dulu. Bila sudah terdaftar di yayasan (mis. alumni SMP atau anak pegawai), data dan nomor induk yayasan terisi otomatis dan tidak diketik ulang.",
					fields: [
						"nik",
						"full_name",
						"birth_place",
						"birth_date",
						"gender",
						"religion",
						"address",
					],
				},
				{
					title: "Data lembaga",
					description:
						"Nomor induk lembaga diterbitkan otomatis sesuai format di menu Nomor induk; isi manual hanya untuk data lama.",
					fields: [
						"nis",
						"nisn",
						"study_group_id",
						"enrolled_on",
						"boarding_status",
						"study_program_id",
						"entry_year",
						"advisor_employee_id",
					],
				},
			],
			fields: {
				nik: {
					pattern: "^\\d{16}$",
					patternMessage: "NIK harus 16 digit angka.",
					hint: "16 angka sesuai KK. Tanggal lahir dan jenis kelamin terisi sendiri dari nomor ini.",
				},
				nisn: { pattern: "^\\d{10}$", patternMessage: "NISN 10 digit." },
				gender: { kind: "radio", required: true, options: GENDER },
				boarding_status: { kind: "radio", options: BOARDING_STATUS },
				study_group_id: { kind: "entity" },
				grade: { hidden: true },
				person_id: { hidden: true },
				enrolled_on: { required: true, initial: "CURRENT_DATE" },
				entry_year: { initial: String(new Date().getFullYear()) },
				advisor_employee_id: {
					kind: "person",
					ref: "mod_employees",
					label: "Dosen PA",
				},
			},
			...ACADEMIC,
			deleteBlocked: () =>
				"Peserta didik tidak dihapus; ubah status menjadi mutasi/keluar/lulus.",
			sensitive: "NIK dimasker untuk peran tanpa izin lihat penuh.",
			children: [
				{
					table: "core_guardianships",
					fk: "student_id",
					label: "Orang tua & wali",
					singular: "Orang tua/wali",
					columns: ["full_name", "relation", "phone", "occupation"],
					create: true,
					edit: true,
				},
				{
					table: "stu_transfers",
					fk: "student_id",
					label: "Riwayat mutasi",
					columns: [
						"transfer_number",
						"kind",
						"to_unit_id",
						"effective_on",
						"status",
					],
				},
			],
			createLabel: "Tambah peserta didik",
		},
		{
			key: "wali",
			table: "core_guardianships",
			label: "Orang tua & wali",
			singular: "Orang tua/wali",
			icon: "users",
			group: "Buku induk",
			description:
				"Ayah, ibu, dan wali tiap peserta didik. Orang tua dengan beberapa anak cukup memakai NIK yang sama.",
			columns: [
				"full_name",
				"relation",
				"student_id",
				"phone",
				"occupation",
				"is_primary",
			],
			search: ["full_name", "phone"],
			form: [
				{
					title: "Hubungan",
					fields: ["student_id", "relation", "is_primary"],
				},
				{
					title: "Data orang tua/wali",
					description:
						"NIK yang sudah terdaftar memakai data yang tersimpan, jadi nama dan tanggal lahir boleh dikosongkan.",
					fields: ["nik", "full_name", "birth_date", "gender", "occupation"],
				},
				{ title: "Kontak", fields: ["phone", "email", "address_line"] },
			],
			fields: GUARDIAN_FIELDS,
			...ACADEMIC,
			sensitive: "NIK dan alamat dimasker untuk peran yang hanya melihat.",
			createLabel: "Tambah orang tua/wali",
		},
		{
			key: "dosen-pa",
			table: "mod_students",
			label: "Dosen PA",
			singular: "Dosen PA",
			icon: "users",
			units: ["HIGHER_ED"],
			scopes: ["INSTITUTION"],
			custom: "students/advisors",
			...ACADEMIC,
		},
		{
			key: "pindah-lembaga",
			table: "stu_transfers",
			label: "Pindah lembaga & mutasi",
			singular: "Mutasi",
			icon: "repeat",
			group: "Mutasi",
			custom: "students/transfer",
			...ACADEMIC,
		},
		{
			key: "mutasi",
			table: "stu_transfers",
			label: "Riwayat mutasi",
			singular: "Mutasi",
			icon: "list",
			group: "Mutasi",
			columns: [
				"transfer_number",
				"student_id",
				"kind",
				"from_unit_id",
				"to_unit_id",
				"effective_on",
				"status",
			],
			filters: ["status", "kind", "to_unit_id"],
			search: ["transfer_number", "school_name"],
			sort: { field: "effective_on", dir: "desc" },
			fields: {
				student_id: { kind: "person", ref: "mod_students" },
				kind: { kind: "radio", label: "Jenis mutasi" },
				from_unit_id: {
					kind: "entity",
					ref: "core_institutions",
					label: "Dari lembaga",
				},
				to_unit_id: {
					kind: "entity",
					ref: "core_institutions",
					label: "Ke lembaga",
					required: true,
					endpoint: "/api/v1/students/transfers/targets",
					hint: "Lembaga lain di yayasan ini dengan jenjang yang sama.",
					showWhen: { field: "kind", in: ["INTERNAL"] },
				},
				school_name: {
					label: "Sekolah asal/tujuan",
					required: true,
					hint: "Sekolah di luar yayasan.",
					showWhen: { field: "kind", in: ["OUT", "IN"] },
				},
				to_group_id: {
					label: "Masuk ke kelas",
					showWhen: { field: "kind", in: ["IN"] },
				},
				effective_on: { initial: "CURRENT_DATE" },
				new_member_number: { label: "Nomor induk baru" },
				document_key: {
					kind: "file",
					required: true,
					label: "Surat pindah dari sekolah asal",
					accept: "application/pdf,image/*",
					showWhen: { field: "kind", in: ["IN"] },
				},
			},
			form: [
				{
					title: "Mutasi",
					description:
						"Lembaga asal mengikuti lembaga yang sedang dibuka. Surat pindah untuk siswa yang keluar dibuat otomatis lewat tombol Cetak surat pindah; hanya siswa masuk yang perlu unggah surat.",
					fields: [
						"student_id",
						"kind",
						"to_unit_id",
						"school_name",
						"to_group_id",
						"reason",
						"effective_on",
						"document_key",
					],
				},
			],
			...ACADEMIC,
			editBlocked: (r) =>
				r.status === "DRAFT"
					? null
					: "Mutasi yang sudah diajukan tidak diubah; batalkan lalu buat yang baru.",
			deleteBlocked: (r) =>
				r.status === "DRAFT"
					? null
					: "Mutasi yang sudah diajukan tidak dihapus; batalkan.",
			createLabel: "Ajukan mutasi",
		},
		{
			key: "alumni",
			table: "mod_students",
			label: "Alumni & lulusan",
			labels: { HIGHER_ED: "Alumni", NON_FORMAL: "Lulusan kursus" },
			singular: "Alumni",
			icon: "award",
			group: "Mutasi",
			columns: ["full_name", "nis", "grade", "enrolled_on", "status"],
			search: ["full_name", "nis"],
			query: { status: "GRADUATED" },
			readonly: true,
			rowActions: false,
			emptyHint:
				"Siswa masuk ke daftar ini setelah statusnya diubah menjadi Lulus.",
			...ACADEMIC,
			children: [
				{
					table: "stu_transfers",
					fk: "student_id",
					label: "Lanjut ke lembaga lain",
					columns: ["kind", "to_unit_id", "status"],
				},
			],
		},
		{
			key: "ppdb-gelombang",
			table: "ppdb_waves",
			label: "Gelombang SPMB",
			labels: {
				HIGHER_ED: "Gelombang PMB",
				PESANTREN: "Gelombang santri baru",
				DINIYAH: "Gelombang santri baru",
			},
			singular: "Gelombang",
			icon: "calendar",
			group: "Penerimaan",
			units: [...NOT_COURSE],
			columns: [
				"name",
				"academic_year_id",
				"track",
				"opens_on",
				"closes_on",
				"quota",
				"form_fee_minor",
				"status",
			],
			filters: ["status", "track", "academic_year_id"],
			...ACADEMIC,
			intro: "students/admission-page",
			description:
				"Tiap gelombang menerima pendaftar untuk satu tahun ajaran, selama tanggal buka sampai tutup.",
			fields: {
				academic_year_id: {
					label: "Tahun ajaran masuk",
					hint: "Kosongkan untuk memakai tahun ajaran berikutnya setelah tanggal buka.",
				},
			},
			children: [
				{
					table: "ppdb_applications",
					fk: "wave_id",
					label: "Pendaftar",
					columns: ["registration_number", "full_name", "test_score", "status"],
				},
			],
		},
		{
			key: "ppdb-pendaftar",
			table: "ppdb_applications",
			label: "Pendaftar SPMB",
			labels: {
				HIGHER_ED: "Pendaftar PMB",
				PESANTREN: "Calon santri",
				DINIYAH: "Calon santri",
			},
			singular: "Pendaftar",
			icon: "user-plus",
			group: "Penerimaan",
			units: [...NOT_COURSE],
			columns: [
				"registration_number",
				"full_name",
				"origin_school",
				"wave_id",
				"test_score",
				"fee_status",
				"status",
			],
			columnsBy: {
				HIGHER_ED: [
					"registration_number",
					"full_name",
					"origin_school",
					"study_program_id",
					"test_score",
					"fee_status",
					"status",
				],
			},
			search: ["registration_number", "full_name", "nik"],
			filters: ["status", "fee_status", "wave_id"],
			...ACADEMIC,
			fields: {
				gender: { kind: "radio", options: GENDER },
				// "Terdaftar" is reached with the button that also creates the student.
				status: {
					kind: "select",
					options: [
						{ value: "SUBMITTED", label: "Terkirim" },
						{ value: "VERIFIED", label: "Data diperiksa" },
						{ value: "TESTED", label: "Sudah tes" },
						{ value: "ACCEPTED", label: "Diterima" },
						{ value: "REJECTED", label: "Ditolak" },
					],
					hint: "Pendaftar yang punya akun dikabari setiap status berubah.",
				},
			},
		},
	],
};
