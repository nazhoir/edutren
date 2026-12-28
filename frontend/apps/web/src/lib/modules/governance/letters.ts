import type { ModuleUi } from "../types";

export const letters: ModuleUi = {
	code: "letters",
	label: "Persuratan & Perizinan",
	icon: "mail",
	description:
		"Templat & editor surat dengan kolom gabung, penomoran otomatis, ajuan surat dari portal siswa/wali/guru, surat masuk + disposisi, persetujuan, dan tanda tangan elektronik ber-QR.",
	views: [
		{
			key: "editor",
			table: "mod_letters",
			label: "Buat surat (editor)",
			singular: "Surat",
			icon: "edit",
			group: "Surat keluar",
			custom: "letters/editor",
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
		},
		{
			key: "surat",
			table: "mod_letters",
			label: "Surat keluar",
			singular: "Surat",
			icon: "send",
			group: "Surat keluar",
			columns: [
				"letter_number",
				"title",
				"recipient",
				"letter_date",
				"sign_document_id",
				"status",
			],
			search: ["letter_number", "title", "recipient"],
			filters: ["status", "template_id"],
			sort: { field: "letter_date", dir: "desc" },
			form: [
				{
					title: "Surat",
					description:
						"Nomor surat diberikan otomatis saat surat disetujui (format di menu Nomor induk → Surat).",
					fields: [
						"template_id",
						"title",
						"recipient",
						"classification_code",
						"letter_date",
						"body",
					],
				},
			],
			fields: {
				body: {
					kind: "richtext",
					rows: 10,
					label: "Isi surat",
					hint: "Kolom gabung: {{nama}}, {{nomor_induk}}, {{kelas}}, {{tanggal}}, {{keperluan}}.",
				},
				template_id: { label: "Templat" },
				approval_request_id: { hidden: true },
			},
			editBlocked: (r) =>
				r.status === "SIGNED" || r.status === "REVOKED"
					? "Surat bertanda tangan tidak dapat diubah."
					: r.status === "APPROVED"
						? "Surat yang sudah disetujui hanya dapat ditandatangani."
						: null,
			deleteBlocked: (r) =>
				r.status !== "DRAFT" ? "Hanya draf yang dapat dihapus." : null,
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			detailPanel: "letters/preview",
			createLabel: "Buat surat",
		},
		{
			key: "templat",
			table: "ltr_templates",
			label: "Templat surat",
			singular: "Templat",
			description:
				"Buat kerangka surat agar tidak mengetik ulang dari nol. Isi kode klasifikasi, jabatan penandatangan, dan kerangka teks; untuk mengatur kop, margin, multi-penandatangan, dan posisi QR gunakan Studio Surat.",
			icon: "layout",
			group: "Surat keluar",
			columns: [
				"name",
				"category",
				"classification_code",
				"signer_role",
				"requestable",
				"status",
			],
			filters: ["category", "status", "requestable"],
			search: ["name"],
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			form: [
				{
					title: "Identitas templat",
					description:
						"Templat aktif muncul saat membuat surat di Studio Surat dan (bila diizinkan) saat pengguna mengajukan surat.",
					fields: [
						"name",
						"category",
						"classification_code",
						"signer_role",
						"body",
						"requestable",
						"requires_approval",
						"status",
					],
				},
			],
			fields: {
				name: {
					label: "Nama templat",
					placeholder: "Contoh: Surat Keterangan Siswa Aktif",
					hint: "Nama singkat yang mudah dikenali saat memilih templat.",
				},
				category: {
					label: "Kategori surat",
					hint: "Menentukan jenis surat dan pola penomoran otomatis bila diatur.",
				},
				classification_code: {
					label: "Kode klasifikasi arsip",
					placeholder: "Contoh: KET, UND, SK, atau 421.2",
					hint: "Kode pendek arsip yang dipakai pada nomor surat.",
				},
				signer_role: {
					label: "Jabatan penandatangan",
					placeholder: "Contoh: Kepala Sekolah",
					hint: "Jabatan utama yang menandatangani surat dari templat ini.",
				},
				body: {
					kind: "textarea",
					rows: 10,
					label: "Isi templat",
					placeholder:
						"Contoh: Yang bertanda tangan di bawah ini menerangkan bahwa {nama_penerima}...",
					hint: "Variabel yang didukung: {nama_penerima}, {jabatan_penerima}, {alamat_penerima}, {nomor_surat}, {tanggal_surat}, {perihal}, {lampiran}, {kode_surat}, {nama_organisasi}, {nama_penandatangan}.",
				},
				requestable: {
					label: "Bisa diajukan dari portal",
					hint: "Aktifkan bila siswa, wali, atau pegawai boleh mengajukan surat ini.",
				},
				requires_approval: {
					label: "Perlu persetujuan",
					hint: "Aktifkan bila ajuan wajib disetujui pejabat sebelum diterbitkan.",
				},
				status: {
					hint: "Hanya templat Aktif yang muncul di Studio Surat dan Ajuan surat.",
				},
			},
			detailPanel: "letters/template-preview",
			createLabel: "Tambah templat",
		},
		{
			key: "ajuan",
			table: "ltr_requests",
			label: "Ajuan surat",
			singular: "Ajuan",
			description:
				"Permohonan surat dari portal siswa, wali, dan guru, atau yang dicatat petugas. Pilih Jawab ajuan untuk memberi tahu pemohon.",
			icon: "inbox",
			group: "Layanan",
			columns: [
				"created_at",
				"requester_name",
				"requester_kind",
				"student_id",
				"template_id",
				"purpose",
				"needed_by",
				"status",
			],
			filters: ["status", "requester_kind", "template_id"],
			search: ["requester_name", "purpose"],
			sort: { field: "created_at", dir: "desc" },
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			form: [
				{
					title: "Ajuan surat",
					description:
						"Pilih satu akun pemohon; nama pemohon diambil otomatis dari akun tersebut.",
					fields: [
						"template_id",
						"requester_kind",
						"requester_user_id",
						"purpose",
						"needed_by",
						"note",
					],
				},
			],
			fields: {
				request_number: { hidden: true },
				requester_user_id: {
					kind: "entity",
					ref: "core_users",
					required: true,
					label: "Akun pemohon",
					hint: "Pilih satu akun pengguna; nama pemohon diisi otomatis oleh sistem.",
				},
				requester_name: { hidden: true },
				student_id: { readonly: true, label: "Untuk siswa" },
				letter_id: { hidden: true },
				status: { hidden: true },
				reply: { readonly: true, label: "Jawaban petugas" },
				purpose: {
					label: "Keperluan",
					placeholder: "Contoh: Persyaratan beasiswa semester genap",
				},
			},
			createLabel: "Catat ajuan",
		},
		{
			key: "surat-masuk",
			table: "ltr_incoming",
			label: "Surat masuk",
			singular: "Surat masuk",
			description:
				"Catat surat dari pihak luar. Bila surat perlu segera diteruskan, aktifkan pilihan disposisi di bawah formulir agar tidak perlu berpindah halaman.",
			icon: "mail",
			group: "Agenda",
			columns: [
				"agenda_number",
				"received_on",
				"sender",
				"subject",
				"nature",
				"status",
			],
			filters: ["status", "nature"],
			search: ["agenda_number", "sender", "subject", "letter_number"],
			sort: { field: "received_on", dir: "desc" },
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			form: [
				{
					title: "Surat masuk",
					fields: [
						"agenda_number",
						"received_on",
						"letter_number",
						"letter_date",
						"sender",
						"subject",
						"nature",
						"attachment_key",
					],
				},
			],
			fields: {
				agenda_number: {
					label: "Nomor agenda",
					placeholder: "Contoh: 012/SM/XII/2026",
				},
				letter_number: {
					hidden: false,
					required: true,
					label: "Nomor surat pengirim",
					placeholder: "Contoh: 045/DISDIK/XII/2026",
				},
				sender: {
					label: "Pengirim",
					placeholder: "Contoh: Dinas Pendidikan Kota",
				},
				subject: {
					label: "Perihal",
					placeholder: "Contoh: Undangan rapat koordinasi komite",
					hint: "Ringkasan isi atau perihal utama surat masuk.",
				},
				attachment_key: {
					kind: "file",
					purpose: "LETTER_ATTACHMENT",
					accept: "application/pdf,image/*",
					label: "Scan surat",
				},
				status: { hidden: true },
			},
			children: [
				{
					table: "ltr_dispositions",
					fk: "incoming_id",
					label: "Disposisi",
					columns: ["to_employee_id", "instruction", "due_on", "status"],
					create: true,
				},
			],
			createLabel: "Catat surat masuk",
		},
		{
			key: "disposisi",
			table: "ltr_dispositions",
			label: "Disposisi",
			singular: "Disposisi",
			description:
				"Status disposisi dikelola otomatis oleh sistem: dimulai dari Terkirim saat dibuat, lalu diperbarui lewat tombol Perbarui status menjadi Dibaca atau Selesai.",
			icon: "send",
			group: "Agenda",
			columns: [
				"incoming_id",
				"to_employee_id",
				"instruction",
				"due_on",
				"status",
			],
			filters: ["status", "instruction"],
			sort: { field: "due_on", dir: "asc" },
			read: "LETTER_PROCESS",
			write: "LETTER_PROCESS",
			form: [
				{
					title: "Disposisi",
					description:
						"Status awal diatur otomatis sebagai Terkirim oleh sistem.",
					fields: [
						"incoming_id",
						"to_employee_id",
						"instruction",
						"due_on",
						"note",
					],
				},
			],
			fields: {
				to_employee_id: {
					kind: "person",
					ref: "mod_employees",
					label: "Diteruskan kepada",
				},
				status: { hidden: true },
				response: { hidden: true },
			},
		},
	],
};
