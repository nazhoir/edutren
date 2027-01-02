// What a row button does, in one or two sentences above its form. An action whose result cannot be
// undone, or surprises, says so itself in `confirm` and needs no entry here.

export const ACTION_GUIDES: Record<string, string> = {
	"ind_pkl_placements.journals":
		"Mencatat kegiatan siswa di tempat PKL untuk satu hari.",
	"ind_pkl_daily_journals.validate":
		"Menandai bahwa pembimbing sudah membaca jurnal ini dan isinya benar.",
	"rpt_cards.dispensations":
		"Mencatat kesepakatan khusus untuk rapor siswa ini, misalnya karena tunggakan. Ini hanya catatan: Edutren tidak menahan rapor karena tagihan.",
	"edu_leave_permits.status":
		"Menyetujui atau menolak izin keluar yang diajukan.",
	"saf_discipline_points.status":
		"Mencatat sejauh mana pelanggaran ini ditangani: dibuka, diproses, lalu ditutup.",
	"bk_sessions.status": "Mencatat apakah sesi konseling ini jadi dilaksanakan.",
	"bk_referrals.status": "Mencatat perkembangan dan hasil rujukan ini.",
	"bk_behavior_contracts.status":
		"Menilai apakah kesepakatan dalam kontrak ini dipenuhi.",
	"bk_classical_services.status":
		"Menandai layanan ini sudah dilaksanakan. Evaluasinya boleh diisi sekarang atau nanti.",
	"bk_cases.status":
		"Menandai kasus sedang dibuka, dipantau, atau sudah selesai.",
	"bk_cases.access":
		"Orang yang dipilih dapat membaca berkas kasus ini, misalnya wali kelas yang ikut mendampingi.",
	"edu_promotion_batches.fill":
		"Memasukkan siswa ke daftar ini beserta nilai rata-rata dan kehadirannya. Keputusan yang sudah dibuat tidak berubah.",
	"edu_promotion_batches.decide":
		"Memberi keputusan yang sama kepada semua siswa yang belum diputuskan.",
	"cur_teaching_modules.submit":
		"Modul dikirim untuk diperiksa. Isinya terkunci sampai disetujui atau dikembalikan.",
	"cur_teaching_modules.approve":
		"Modul dinyatakan layak dipakai dan dapat diterbitkan ke kelas e-learning.",
	"cur_teaching_modules.publish":
		"Isi modul ini muncul sebagai materi di kelas e-learning yang dipilih.",
	"stu_transfers.status": "Mencatat sampai di mana mutasi ini diproses.",
	"ppdb_waves.status":
		"Calon siswa hanya melihat dan dapat mendaftar di gelombang yang dibuka.",
	"mod_students.status":
		"Dipakai saat siswa cuti, pindah, lulus, keluar, atau kembali aktif.",
	"pt_academic_leaves.decide":
		"Bila disetujui, status semester mahasiswa ini menjadi cuti.",
	"pt_krs_entries.status":
		"Mengajukan, menyetujui, menolak, atau membuka lagi KRS ini. Status kelas di dalamnya ikut berubah.",
	"pt_grades.revise":
		"Nilai yang sudah final diganti dengan nilai baru. Alasannya ikut tersimpan.",
	"pt_mbkm_rpl_conversions.status":
		"Menyetujui atau menolak pengakuan SKS dari kegiatan ini.",
	"pt_theses.stage": "Memindahkan tugas akhir ke tahap pengerjaan berikutnya.",
	"saf_evote_elections.status":
		"Siswa hanya dapat memilih selama pemilihan dibuka.",
	"saf_evote_elections.voters":
		"Hanya siswa di daftar ini yang dapat memilih. Kosongkan kelas dan siswa untuk memasukkan semua siswa aktif.",
	"saf_evote_elections.edit": "Mengubah nama dan jadwal pemilihan.",
	"mod_invoices.installments":
		"Sisa tagihan dibagi menjadi beberapa angsuran bulanan. Setiap angsuran yang dibayar mengurangi tagihan ini.",
	"mod_invoices.credit-notes":
		"Mengurangi tagihan yang sudah dibayar, misalnya karena salah nominal. Berlaku setelah disetujui.",
	"mod_expense_claims.pay":
		"Klaim ditandai sudah dibayar kepada pegawai, dan pengeluarannya masuk jurnal.",
	"mod_wallets.unfreeze":
		"Dompet dapat dipakai lagi. Kunci karena salah PIN juga ikut dibuka.",
	"mod_wallets.topup":
		"Catat setelah uang tunai diterima. Saldo bertambah saat itu juga.",
	"mod_wallets.debit":
		"Mengurangi saldo dompet saat itu juga. PIN pemilik diminta bila sudah disetel.",
	"mod_wallets.internal-transfer":
		"Memindahkan uang antara saldo belanja dan tabungan milik orang yang sama.",
	"mod_wallets.limit":
		"Jumlah paling banyak yang dapat dibelanjakan dalam satu hari. Isi 0 bila tanpa batas.",
	"mod_wallets.pin":
		"PIN diminta saat pemilik membayar atau menarik saldo. Biarkan pemilik dompet yang mengetiknya.",
	"mod_wallets.savings":
		"Membuat tabungan baru di dalam dompet ini, misalnya untuk studi wisata. Isinya dipindah dari saldo lewat Pindah dana.",
	"mod_wallets.mandates":
		"Wali mengizinkan tagihan anaknya dipotong langsung dari dompet ini, sampai batas per bulan.",
	"mod_wallets.auto-debit":
		"Membayar tagihan ini langsung dari saldo dompet, memakai izin yang sudah diberikan wali.",
	"mod_wallet_mandates.revoke":
		"Izin wali dicabut. Tagihan tidak lagi dipotong dari dompet lewat izin ini.",
	"mod_approval_requests.decide":
		"Keputusan Anda diteruskan ke penyetuju berikutnya, atau menjadi keputusan akhir bila Anda yang terakhir.",
	"mod_approval_requests.resubmit":
		"Pengajuan yang diminta diperbaiki dikirim lagi dan mulai dari penyetuju pertama.",
	"ltr_dispositions.status":
		"Mencatat tindak lanjut Anda atas surat yang diteruskan.",
	"ltr_requests.status":
		"Pemohon menerima pemberitahuan berisi jawaban dan pesan ini.",
	"jrn_peer_reviews.complete":
		"Mencatat rekomendasi dan catatan reviewer untuk naskah ini.",
	"qa_ptk_actions.verify":
		"Auditor menyatakan tindakan koreksi ini sudah benar dilakukan.",
	"jrn_submissions.status":
		"Mencatat naskah sudah sampai tahap mana, dari diterima sampai terbit.",
	"jrn_submissions.reviews":
		"Menugaskan seorang reviewer untuk menelaah naskah ini.",
	"lppm_grants.status": "Mencatat perkembangan usulan hibah ini.",
	"lppm_campus_activities.status": "Mencatat perkembangan kegiatan ini.",
	"pddikti_sync_configs.job":
		"Menyiapkan data untuk dikirim ke Neo Feeder. Pengirimannya dilakukan dari daftar sinkronisasi.",
	"pddikti_sync_jobs.dispatch":
		"Data yang sudah disiapkan dikirim ke Neo Feeder sekarang.",
	"qa_ami_cycles.status": "Mencatat tahap audit mutu internal ini.",
	"qa_ami_findings.status": "Mencatat apakah temuan ini sudah ditangani.",
	"qa_ami_findings.ptk": "Menambah langkah perbaikan untuk temuan ini.",
	"qa_spme_accreditations.status": "Mencatat tahap pengajuan akreditasi ini.",
	"repo_items.status":
		"Karya hanya dapat ditemukan pembaca setelah diterbitkan.",
	"repo_items.files":
		"Menambah satu bagian karya, misalnya Bab 1 atau naskah lengkap.",
	"mod_leave_requests.decide":
		"Cuti yang disetujui mengurangi sisa kuota pegawai dan tercatat di presensinya.",
	"mod_payroll_runs.payslips":
		"Menambah slip untuk satu pegawai. Untuk semua pegawai sekaligus, pakai Hitung gaji.",
	"mod_payslips.edit":
		"Mengubah dasar perhitungan slip ini. Potongan dan gaji bersih dihitung ulang.",
	"hr_transfers.status": "Mencatat sampai di mana mutasi pegawai ini diproses.",
	"mod_applicants.stage": "Memindahkan pelamar ke tahap seleksi berikutnya.",
	"mod_employees.status":
		"Dipakai saat pegawai nonaktif, pensiun, berhenti, atau aktif kembali.",
	"mod_asset_loans.return":
		"Aset dicatat sudah kembali dan dapat dipinjam lagi.",
	"mod_inventory_items.adjust":
		"Menambah atau mengurangi jumlah stok, misalnya setelah barang masuk atau rusak.",
	"mod_inventory_items.price": "Harga baru dipakai untuk transaksi berikutnya.",
	"mod_assets.loans":
		"Mencatat siapa yang meminjam aset ini dan kapan kembali.",
	"mod_assets.tickets":
		"Aset ditandai rusak sampai semua tiket kerusakannya selesai.",
	"mod_asset_tickets.status":
		"Mencatat perbaikan. Aset tidak lagi ditandai rusak setelah semua tiketnya ditutup.",
	"pos_products.stock":
		"Menyamakan stok di sistem dengan jumlah barang yang ada di rak.",
	"pos_shifts.deposit":
		"Mencatat uang dari laci yang diserahkan kepada bendahara.",
	"pos_purchases.receive": "Stok barang bertambah sesuai daftar pembelian ini.",
	"pos_purchases.revise":
		"Mengembalikan pesanan ke draf agar bisa diubah, atau membatalkannya.",
	"alm_posts.status": "Alumni hanya melihat kiriman yang masih aktif.",
	"ins_plans.status": "Menghentikan atau melanjutkan rencana cicilan ini.",
	"ins_schedules.pay":
		"Mencatat pembayaran satu angsuran. Rencana selesai setelah semua angsuran dibayar.",
	"zis_programs.status": "Mencatat apakah program ini masih berjalan.",
	"kop_loans.pay":
		"Mencatat angsuran yang dibayar anggota. Pinjaman otomatis lunas saat sisanya nol.",
	"shp_orders.deliver":
		"Pesanan diserahkan kepada pengambil dan pembayarannya dicatat.",
	"gst_bookings.status":
		"Mencatat tamu sudah datang, sudah keluar, atau batal menginap.",
	"ksk_devices.status":
		"Perangkat nonaktif tidak dapat dipakai sampai diaktifkan lagi.",
	"oapi_webhooks.status":
		"Selama nonaktif, kejadian baru tidak dikirim ke alamat tujuan.",
	"lib_catalog_books.copies":
		"Satu eksemplar adalah satu buku fisik di rak, dengan kode batangnya sendiri.",
	"lms_submissions.grade": "Siswa melihat nilai dan catatan ini di portalnya.",
	"cbt_exams.sessions": "Ujian baru dapat dikerjakan rombel yang punya sesi.",
	"cbt_question_banks.questions":
		"Soal masuk ke bank ini dan dapat dipakai di ujian maupun kuis.",
	"cbt_exam_sessions.status":
		"Siswa hanya dapat mengerjakan ujian selama sesinya berlangsung.",
	"cbt_exam_sessions.proctor-report":
		"Mencatat jalannya ujian: yang hadir, yang tidak, dan kejadian khusus.",
	"cms_websites.domain":
		"Menampilkan situs ini di alamat milik lembaga sendiri.",
	"cms_blog_posts.status":
		"Hanya artikel yang diterbitkan yang tampil di situs.",
	"cbt_questions.edit": "Mengubah soal di bank soal ini.",
	"lib_circulations.return":
		"Buku kembali tersedia untuk dipinjam. Isi denda bila terlambat atau rusak.",
	"lms_courses.enroll":
		"Siswa di luar rombel ini ikut belajar di kelas daring ini.",
	"mod_employees.sk": "Mencatat surat keputusan kepegawaian untuk pegawai ini.",
};
