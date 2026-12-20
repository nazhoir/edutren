# F3.08 — Penandatanganan paket `.pmod`: rotasi dan pencabutan kunci

- **Status**: SEBAGIAN. Kriteria uji (paket kunci dicabut ditolak; rotasi tanpa downtime) terpenuhi. Lingkup belum
  mencakup tanda tangan image dan prosedur kunci privat offline.
- **Waktu**: 2026-12-20T18:14:29+07:00
- **Pelaksana**: Claude (AI agent)
- **Dependensi**: F0.11 (DONE).

## Yang dibuat
- `backend/crates/edutren-core/src/artifact_trust.rs`: daftar kunci tepercaya `key_id:hex` (Ed25519, 32 byte) dan
  daftar pencabutan. `check()` mencari kunci yang tidak dicabut; bila tanda tangan cocok dengan kunci yang dicabut,
  hasilnya `Revoked` (bukan `Invalid`). Hex diperiksa ketat (digit hex saja).
- Konfigurasi baru: `EDUTREN_MODULE_ARTIFACT_KEYS`, `EDUTREN_MODULE_ARTIFACT_REVOKED_KEYS`. Jalur lama
  `EDUTREN_MODULE_ARTIFACT_PUBLIC_KEY` tetap dipakai sebagai kunci `default` bila daftar kosong.
- `module_artifacts.rs`: pemasangan paket (`install_module_package`) dan pengambilan index (`ensure_binary`)
  memakai daftar tepercaya. Kode galat baru `MODULE_SIGNING_KEY_REVOKED`; tanda tangan tak dikenal tetap
  `MODULE_PACKAGE_SIGNATURE_INVALID` / `MODULE_INDEX_SIGNATURE_INVALID`.
- `config.rs`: dua field baru; literal `AppConfig` di `module_host.rs` dan `tests/authz/tests/matrix.rs` diperbarui.
- `docs/07-deployment/deployment-guide.md` §6: dua variabel baru dengan prosedur rotasi singkat.

## Uji
- Unit (`artifact_trust.rs`): rotasi (kunci lama+baru sah → lama dicabut), tanda tangan salah/pesan berubah ditolak,
  konfigurasi tidak sah ditolak, jalur kunci tunggal, hex harus digit hex murni.
- Tenant (`module_packages.rs::rotasi_dan_pencabutan_kunci_paket`): fase 1 kedua kunci sah; fase 2 kunci lama dicabut
  → paket kunci lama `MODULE_SIGNING_KEY_REVOKED`, paket kunci baru diterima dari sisi tanda tangan, kunci asing
  `MODULE_PACKAGE_SIGNATURE_INVALID`. Modul fase 1 dicopot di akhir uji.

| Perintah | Hasil |
|---|---|
| `infra/dev-test.sh cargo test -p edutren-core` | lulus (168 uji inti) |
| `infra/dev-test.sh cargo test -p edutren-tenant-tests --test module_packages` | 3/3, diulang 3 kali |
| peran produksi, `module_packages` | 3/3 |
| `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` | OK |

## Temuan selama uji
- Uji `pasang_paket_dilayani_tanpa_restart_lalu_copot_404` gagal bila uji lain berjalan di menit yang sama: nama
  layanan `pkt-{suffix[..8]}` dari UUIDv7 hanya berisi waktu, sehingga dua uji bisa berbagi nama layanan. Uji baru
  memakai bagian acak UUID. Uji lama masih memakai pola itu (belum diubah; catatan untuk F4/F6 kebersihan uji).
- Basis data uji menyimpan modul yang tertinggal dari percobaan gagal; dibersihkan manual dari `edutren_test`
  (`core_module_*` dengan awalan `uji_`/`pkt-`).

## Sisa
1. Tanda tangan **image** (Docker/Podman) belum memakai skema yang sama; belum ada di kode.
2. **Kunci privat offline**: prosedur pembuatan dan penyimpanan kunci penandatangan belum didokumentasikan.
3. Daftar pencabutan hanya berisi `key_id` dari konfigurasi; belum ada sumber pencabutan terpusat.

## Catatan pemilik (ditunda)
- Kunci penandatanganan `.pmod`/index di F3.08 **bukan** kunci lisensi. Kunci lisensi (token `EDT1`, Ed25519,
  `EDUTREN_LICENSE_PUBLIC_KEY`) dikelola `edutren-console` (K-46, K-47). Keduanya terpisah.
- Pemilik meminta agar pekerjaan terkait kunci lisensi dicatat dan **dikerjakan nanti**, tidak sekarang.

## Skrip penandatanganan (`tools/release/sign_release.sh`)
- Mode `package` (paket `.pmod`: Ed25519 atas digest SHA-256 mentah), `index` (Ed25519 atas isi `index.json`), dan
  `pubkey` (mencetak `key_id:hex_publik` untuk `EDUTREN_MODULE_ARTIFACT_KEYS`).
- Skrip tidak membuat kunci. Menolak kunci di dalam repo, izin lebih longgar dari 600, kunci bukan Ed25519, dan
  berkas `.sig` yang sudah ada. Tanda tangan diverifikasi ulang dengan openssl sebelum ditulis.
- Uji (kunci uji sekali pakai di scratchpad, dihapus setelahnya): pubkey, package, index OK; penimpaan `.sig`,
  izin 644, dan kunci di dalam repo ditolak. Hasil `.sig` 128 hex + newline.
- Verifikasi end-to-end: tanda tangan `package` dan `index` dari skrip (kunci uji sekali pakai) diterima
  `ArtifactTrust::check` (`from_config`) di `infra/dev-rust.sh cargo test -p edutren-core` (1 passed); pesan yang
  diubah ditolak (`Invalid`) dan kunci dicabut (`Revoked`). Tes sementara dan kunci uji sudah dihapus.
