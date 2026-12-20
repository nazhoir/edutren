# Kunci penandatanganan rilis: pembuatan, penyimpanan offline, rotasi, dan pencabutan

Dokumen ini adalah prosedur untuk F3.08. Kunci penandatanganan rilis dipakai untuk paket modul (`.pmod`),
index modul, dan image container. Prosedur ini **bukan** untuk kunci lisensi (`EDT1`, dikerjakan nanti; lihat
`docs/implementation-plan/DECISIONS.md`).

## 1. Dua pasang kunci

| Untuk | Format kunci | Skrip | Diverifikasi server dengan |
|---|---|---|---|
| Paket `.pmod` dan `index.json` | Ed25519 (PEM PKCS#8) | `tools/release/sign_release.sh` | `EDUTREN_MODULE_ARTIFACT_KEYS` (`key_id:hex`) |
| Image container (Docker/Podman) | ECDSA P-256 format cosign (terenkripsi) | `tools/release/sign_image.sh` | kunci publik cosign di pipeline rilis dan deploy |

Kunci image memakai format cosign karena `cosign` tidak membaca PKCS#8 Ed25519 (`unsupported pem type: PRIVATE KEY`).
Akibatnya ada dua pasang kunci, bukan satu. Lingkup F3.08 di `TASKS.md` menyebut satu skema Ed25519; penyimpangan
ini perlu disetujui pemilik.

## 2. Aturan yang tidak boleh dilanggar

- Kunci privat **tidak pernah** masuk repo, server produksi, CI, atau layanan cloud.
- Kunci privat hanya ada di media terenkripsi (lihat bagian 4). Izin berkas maksimal `600`.
- Passphrase tidak ditulis ke berkas dan tidak dimasukkan ke riwayat shell. Simpan di pengelola sandi.
- Skrip tidak membuat kunci dan tidak mencetak kunci privat. Pembuatan kunci dilakukan manual oleh pemegang kunci.
- Setiap penandatanganan dicatat: tanggal, nama pemegang kunci, berkas atau digest yang ditandatangani, dan `key_id`.

## 3. Mesin offline

- Mesin khusus, bukan laptop kerja. Tidak dipakai untuk browsing, email, atau sinkronisasi cloud.
- Sistem operasi Debian/Ubuntu dengan disk terenkripsi (LUKS).
- Saat operasi kunci, jaringan dimatikan dan diverifikasi (`ip link` hanya menampilkan `lo` aktif).
- Perangkat lunak yang dibutuhkan dipasang sebelumnya dari mesin online, lalu dibawa lewat USB terverifikasi:
  - `openssl` (untuk kunci Ed25519 dan kunci publik).
  - `cosign` v2.5.0 dari rilis resmi. Verifikasi `sha256sum -c` terhadap `cosign_checksums.txt` rilis yang sama.
    Checksum ini hanya membuktikan berkas tidak rusak terhadap rilis yang sama, bukan keaslian penerbit. Untuk
    keaslian, bandingkan juga dengan sumber lain yang Anda percaya.

## 4. Media penyimpanan

- Dua USB terenkripsi (misalnya LUKS). Satu disimpan di brankas, satu lagi di lokasi terpisah sebagai cadangan.
- Setiap media diberi label dengan `key_id` dan tanggal pembuatan, tanpa menyebut passphrase.
- Pemindahan media dicatat di log penandatanganan.

## 5. Pembuatan kunci (sekali, per pasangan)

Dijalankan di mesin offline, di direktori di media terenkripsi:

```
umask 077
# Ed25519 untuk paket dan index
openssl genpkey -algorithm ED25519 -out modul-ed25519.pem
chmod 600 modul-ed25519.pem
sign_release.sh pubkey --key modul-ed25519.pem --key-id <KEY_ID>   # cetak entri EDUTREN_MODULE_ARTIFACT_KEYS

# ECDSA P-256 format cosign untuk image (passphrase diminta saat pembuatan)
cosign generate-key-pair           # menghasilkan cosign.key (terenkripsi) dan cosign.pub
chmod 600 cosign.key
```

`<KEY_ID>` hanya huruf, angka, `.`, `_`, dan `-`. Entri publik `<KEY_ID>:<hex>` dimasukkan ke
`EDUTREN_MODULE_ARTIFACT_KEYS` di server. Kunci publik image (`cosign.pub`) disalin ke pipeline yang memverifikasi image.

## 6. Penandatanganan

Paket dan index:

```
sign_release.sh package --key modul-ed25519.pem --key-id <KEY_ID> PAKET.pmod
sign_release.sh index   --key modul-ed25519.pem --key-id <KEY_ID> index.json
```

Image (selalu lewat digest, bukan tag):

```
COSIGN_PASSWORD=...  sign_image.sh sign --key cosign.key REPO@sha256:<DIGEST>
sign_image.sh verify --pubkey cosign.pub REPO@sha256:<DIGEST>
```

**Batasan image yang belum diuji.** `cosign sign` mengunggah tanda tangan ke registry. Mesin offline tidak bisa
menjangkau registry, sehingga penandatanganan image dari mesin yang benar-benar terputus belum tersedia. Alur yang
perlu diuji sebelum dipakai: (a) `cosign sign --upload=false` di mesin offline, lalu unggah tanda tangan dari mesin
online; atau (b) penandatanganan dilakukan dari mesin online yang hanya menyimpan kunci di media terenkripsi yang
dipasang sementara. Pilihan ini harus diputuskan pemilik. Sampai diputuskan, pengujian dilakukan dengan kunci uji
sekali pakai (`SIGN_IMAGE_INSECURE_REGISTRY=1` hanya untuk registry HTTP lokal).

## 7. Rotasi

1. Buat pasangan kunci baru (bagian 5) dengan `key_id` baru.
2. Tambahkan kunci publik baru ke `EDUTREN_MODULE_ARTIFACT_KEYS` di server. Kunci lama tetap sah sementara.
3. Tandatangani ulang paket dan image yang masih dipakai dengan kunci baru.
4. Cabut kunci lama (bagian 8) setelah semua artefak aktif ditandatangani ulang.

Rotasi tanpa downtime sudah diuji (`module_packages.rs::rotasi_dan_pencabutan_kunci_paket`).

## 8. Pencabutan (kunci bocor atau dicurigai bocor)

1. Cabut `key_id` tersebut: daftar pencabutan di `artifact_trust.rs` menolak paket yang ditandatangani kunci itu
   (`MODULE_SIGNING_KEY_REVOKED`).
2. Buat kunci pengganti dan tandatangani ulang semua artefak aktif.
3. Catat insiden di log penandatanganan, termasuk artefak yang mungkin sudah dipasang dengan kunci bocor.
4. Hapus salinan kunci yang bocor dari semua media yang diketahui, dan rotasi passphrase bila relevan.

## 9. Uji

- `sign_release.sh`: uji dengan kunci Ed25519 sekali pakai di luar repo. Verifikasi `ArtifactTrust::check` lulus.
- `sign_image.sh`: uji dengan `cosign generate-key-pair` sekali pakai dan registry lokal. Kasus yang diuji: tanda
  tangan sah, kunci lain ditolak, image tak ditandatangani ditolak, tag ditolak, izin 644 ditolak, format
  Ed25519 ditolak, kunci di dalam repo ditolak, dan `pubkey` mengeluarkan kunci publik.
- Kunci uji dihapus setelah setiap uji. Kunci produksi tidak pernah ikut dalam uji.

## 10. Yang belum selesai

- Alur penandatanganan image dari mesin yang benar-benar offline (bagian 6).
- Tanda tangan image belum diverifikasi oleh server atau pipeline deploy. Baru skrip yang bisa memverifikasi.
- Kunci lisensi (`EDT1`): dikerjakan nanti, sesuai permintaan pemilik.
