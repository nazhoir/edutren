# Cetak Rapor dari Portal dan Kabar Tata Tertib untuk Wali

## Informasi Task
- ID: 1798299576
- Tugas: permintaan pemilik (2026-12-26): siswa dan wali mencetak rapor dari portal; wali diberi tahu saat ada catatan tata tertib baru
- Keputusan terkait: K-99
- Status: DONE
- Dibuat: 2026-12-26T22:39:36+07:00
- Agent/Pengembang: Claude (AI agent)

## Temuan Awal
- Rapor hanya bisa dibuat lewat API dan tidak ada cara menerbitkannya, sehingga halaman rapor di portal selalu kosong.
- Cetak rapor gagal untuk lembaga di bawah Yayasan karena semesternya milik Yayasan.
- Peran basis data modul terpisah tidak boleh membaca akun dan token HP, jadi modul tidak bisa mengirim notifikasi sendiri.

## Fitur/Target
- [x] **Terbitkan per kelas** di layar Rapor: pilih rombel, siswa yang sudah punya nilai langsung terpilih, rapor yang belum ada dibuat sekaligus
- [x] Aksi **Terbitkan** dan **Tarik kembali** per rapor
- [x] Tombol **Cetak rapor** di portal siswa dan wali; hanya rapor terbit milik sendiri atau anaknya
- [x] Nama kepala lembaga disimpan saat terbit, sehingga sama di cetakan sekolah dan wali
- [x] Wali dengan akun aktif di lembaga itu mendapat notifikasi (aplikasi, email, push sesuai pilihannya) sekali per catatan tata tertib; uraian catatan tidak ikut dikirim

## Catatan
- Nilai pada rapor terbit dihitung saat dibuka. Nilai yang diubah setelah terbit langsung terlihat di portal.
- Push ke HP sungguhan belum diuji (menunggu kredensial push).
