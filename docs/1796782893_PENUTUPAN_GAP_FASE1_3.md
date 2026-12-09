# PENUTUPAN GAP FASE 1-3 (PROFIL ORANG, CUTI, PAYROLL, KARTU, JURNAL BALIK)

## 1. Informasi Task

- Task ID: 1796782893
- Nama Task: Penutupan Gap Fase 1-3 (person_id, cuti ke presensi, cutoff payroll, versi kartu, jurnal balik)
- Tanggal Dibuat: 2026-12-09T02:21:33+07:00
- Terakhir Dikerjakan: 2026-12-09T02:21:33+07:00
- Status: COMPLETED
- Prioritas: HIGH

## 2. Deskripsi Permasalahan

### Kondisi Saat Ini
Migrasi `20261207000010_gap_fixes.sql` sudah menambah kolom `person_id`, `cutoff_date`, `card_version`, `qr_token`, `valid_until`, `reverses_journal_id`, dan izin metode presensi `LEAVE`, tetapi handler belum memakainya. Task `1796751847` mencatat lima butir ini sebagai pekerjaan yang ditunda.

### Permasalahan
- Pegawai, siswa, dan pelamar dengan NIK sama tidak berbagi satu `core_persons`, sehingga identitas orang terpecah antarmodul (BR-IDN-01).
- Cuti yang disetujui tidak muncul di presensi, sehingga rekap GTK menghitung hari cuti sebagai alpa.
- Payroll tidak bisa memotong klaim biaya pada tanggal tertentu; seluruh bulan selalu ikut.
- Kartu cetak ulang tetap aktif bersamaan dengan kartu lama dan tidak punya token QR yang bisa dicabut (BR-CARD-01).
- Jurnal `POSTED` tidak bisa dikoreksi karena trigger append-only menolak UPDATE/DELETE (BR-FIN-01).

### Penyebab
Fase 1-3 menyelesaikan alur utama lebih dulu; kolom pendukung ditambahkan di migrasi gap tetapi implementasi handler ditunda ke penutupan fase.

### Dampak
Data lintas modul tidak dapat disatukan per orang, laporan presensi/payroll tidak akurat, kartu hilang masih bisa dipakai, dan kesalahan jurnal tidak bisa diperbaiki tanpa melanggar aturan audit.

### Hasil Analisis
- `mod-employees`, `mod-students`, `mod-recruitment`: titik pembuatan orang.
- `mod-time-off::decide`: satu-satunya tempat cuti berubah menjadi `APPROVED`.
- `mod-payroll`: `mod_payroll_runs.cutoff_date` dan `mod_expense_claims.created_at`.
- `mod-id-cards::issue`: belum mengisi `qr_token`/`card_version`/`valid_until`.
- `mod-accounting`: trigger `trg_journals_append_only` mengizinkan satu transisi `POSTED -> REVERSED`; kolom `reverses_journal_id`/`reversed_by_journal_id` tersedia.

## 3. Fitur atau Target Pekerjaan

### Tujuan
Menutup kelima gap dengan perubahan sekecil mungkin pada handler yang sudah ada, tanpa tabel atau endpoint baru selain satu endpoint jurnal balik.

### Fitur yang Akan Dibuat atau Diperbaiki
- Fungsi `postren_ensure_person` (migrasi `20261209000190_gap_person_profile.sql`) dan pemanggilannya di employees, students (termasuk impor), dan recruitment.
- Penulisan presensi `LEAVE` saat cuti disetujui.
- `cutoff_date` opsional pada pembuatan payroll run dan penyaringan klaim biaya.
- Versi kartu otomatis, pencabutan kartu lama, `qr_token` 64 heksadesimal, dan `valid_until` pada ID card.
- Endpoint `POST /accounting/journals/{id}/reverse`.
- Perbaikan pembacaan path pada middleware idempotensi agar aturan `/attendance`, `/expenses`, dan `/pos` berlaku di router yang di-`nest`.

### Perilaku yang Diharapkan
- Pegawai dan siswa dengan NIK sama pada scope yang sama menunjuk `person_id` yang sama.
- Cuti `APPROVED` membuat satu baris presensi `LEAVE` per tanggal; tanggal yang sudah punya presensi tidak ditimpa.
- Payroll run menyimpan `cutoff_date`; klaim biaya setelah cutoff tidak masuk gaji periode itu.
- Penerbitan kartu kedua menaikkan `card_version` menjadi 2 dan mengubah kartu aktif sebelumnya menjadi `REVOKED`.
- Jurnal balik menukar debit/kredit, menandai jurnal asal `REVERSED`, dan menolak pembalikan kedua dengan 409.
- Presensi tanpa `Idempotency-Key` ditolak 400; replay dengan key sama mengembalikan id yang sama tanpa membuat baris baru; key sama dengan body berbeda ditolak 422.

### Scope Pekerjaan
Termasuk: kelima handler, satu migrasi fungsi, satu route, perbaikan path idempotensi, dan smoke test.
Tidak termasuk: build EAS/native dan registrasi DOI (butuh kredensial pihak ketiga). Layar web/mobile untuk fitur ini kini termasuk lewat `/operasional` dan `app/operasional.tsx`.

### Acceptance Criteria
- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace` exit 0.
- [x] Smoke `smoke-academic.ps1` lulus 442 assertion (sebelumnya 401).
- [x] Person ID pegawai dan siswa dengan NIK sama identik (dibuktikan query SQL di smoke).
- [x] Cuti disetujui menghasilkan dua baris presensi `LEAVE` untuk rentang dua hari.
- [x] Payroll run mengembalikan `cutoff_date` yang dikirim.
- [x] Kartu kedua bernilai `card_version = 2`; kartu pertama `REVOKED`.
- [x] Jurnal balik menukar debit/kredit; pembalikan kedua 409.
- [x] Presensi tanpa key 400, replay mengembalikan id sama, key sama + body beda 422.

## 4. Solusi

### Pendekatan
Logika lintas modul ditaruh di satu fungsi SQL `postren_ensure_person` agar tiga modul tidak menyalin aturan pencarian/penyisipan. Fitur lain memakai kolom yang sudah ada dan satu endpoint baru untuk jurnal balik.

### Keputusan Teknis
- `postren_ensure_person` mencari berdasarkan NIK + foundation (bila ada) atau NIK + institution, lalu menyisipkan bila belum ada; pemanggil meng-update baris modulnya sendiri.
- Metode presensi memakai `LEAVE` (bukan `CUTI_RESMI`) karena constraint `mod_attendance.method` di migrasi `20261207000010` hanya mengizinkan `LEAVE`.
- `cutoff_date` disimpan sebagai `DATE`; penyaringan memakai `($4::date IS NULL OR created_at::date <= $4::date)` sehingga run tanpa cutoff tetap berperilaku seperti sebelumnya.
- ID card memakai transaksi: cabut kartu `ACTIVE` milik orang yang sama, hitung `MAX(card_version)+1`, lalu sisipkan. Token dibuat dari dua UUIDv7 tanpa tanda hubung (64 karakter) dan dimasukkan ke `qr_payload` agar QR yang tercetak memuat token versi tersebut.
- Jurnal balik memakai `INSERT ... SELECT` yang menukar kolom debit/kredit, sehingga tidak ada logika Rust yang perlu diuji terpisah; trigger append-only tetap terpenuhi karena hanya transisi status yang diubah.

### Alternatif yang Ditolak
- Menambah tabel profil baru: ditolak; `core_persons` sudah ada dan dipakai RLS.
- Menyimpan `CUTI_RESMI`: ditolak; akan memerlukan ALTER constraint dan migrasi data tanpa manfaat.
- Menghapus/mengubah jurnal asal: ditolak; melanggar BR-FIN-01 dan trigger audit.

### Dampak Implementasi
Pembuatan pegawai/siswa/pelamar kini memakai transaksi (dua modul sebelumnya memakai pool langsung). Bila fungsi `postren_ensure_person` gagal, seluruh pembuatan dibatalkan; ini disengaja agar tidak ada orang tanpa profil.

## 5. Progress

### Sudah Selesai
- Migrasi `20261209000190_gap_person_profile.sql` diterapkan (`proname = postren_ensure_person`).
- `mod-employees`, `mod-students` (create + import), `mod-recruitment` mengisi `person_id`.
- Cuti disetujui menulis presensi `LEAVE` per hari dalam rentang.
- Payroll run menerima/menyimpan `cutoff_date`; klaim biaya difilter cutoff.
- ID card: versi otomatis, pencabutan kartu lama, token QR, `valid_until`.
- `POST /accounting/journals/{id}/reverse` tersedia; 409 untuk pembalikan ganda.
- Idempotensi membaca `OriginalUri`, sehingga presensi tanpa key ditolak 400 dan replay tidak menggandakan baris.
- Verifikasi: fmt/clippy/test exit 0; smoke 442 assertion lulus.

### Belum Selesai
- Layar web/mobile untuk fitur ini tersedia di `/operasional` (web) dan `app/operasional.tsx` (mobile); lihat `docs/1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md`.
- Pelamar hanya mendapat `person_id` bila NIK dan tanggal lahir diisi; selain itu tetap NULL.

### Risiko dan Catatan
- `postren_ensure_person` memakai NIK tanpa validasi checksum; validasi tetap di modul pemanggil.
- Pencabutan kartu lama berdasarkan `person_id`; bila satu orang punya beberapa kartu untuk unit berbeda, semua kartu aktif di scope itu dicabut.
- Jurnal balik tidak memeriksa periode tutup buku karena modul accounting belum punya fitur tutup buku.

## 6. Riwayat Pekerjaan

- 2026-12-09T02:21:33+07:00 - Task dibuat dan ditutup: fungsi profil orang, presensi cuti, cutoff payroll, versi kartu, jurnal balik; smoke 435 assertion lulus.
- 2026-12-09T02:29:00+07:00 - Menutup gap replay idempotensi: middleware membaca `OriginalUri`; smoke ditambah 7 assertion menjadi 442 dan lulus.
- 2026-12-09T03:39:49+07:00 - Gap UI ditutup: layar `/operasional` (web) dan `app/operasional.tsx` (mobile) untuk cutoff payroll, jurnal balik, dan dispatch feeder. Detail: `docs/1796787589_FASE5_6_SSR_PUBLIK_DAN_UI_OPERASIONAL.md`.
