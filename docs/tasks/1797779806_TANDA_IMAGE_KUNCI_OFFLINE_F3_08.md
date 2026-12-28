# F3.08 (lanjutan) — Tanda tangan image dan prosedur kunci offline

- **Status**: SEBAGIAN (tetap). Tanda tangan image dan prosedur kunci offline sekarang ada; alur image dari mesin
  offline dan verifikasi di deploy belum.
- **Waktu**: 2026-12-20T22:16:46+07:00
- **Pelaksana**: Claude (AI agent)
- **Disetujui pemilik**: "setuju" atas usulan cosign untuk image dan penulisan prosedur kunci offline.
- **Tugas induk**: `docs/tasks/1797765269_ROTASI_KUNCI_PAKET_F3_08.md`.

## Yang dikerjakan
- `cosign` v2.5.0 dipasang di `~/.local/bin` (tanpa root; `apt` butuh kata sandi). Binary diunduh dari rilis resmi dan
  `sha256sum -c` terhadap `cosign_checksums.txt` rilis yang sama lulus.
- `tools/release/sign_image.sh` (baru): mode `sign`, `verify`, dan `pubkey`.
  - Image wajib dirujuk lewat digest `REPO@sha256:<64 hex>`. Tag ditolak.
  - Kunci privat wajib format cosign terenkripsi (`ENCRYPTED SIGSTORE PRIVATE KEY`), di luar repo, izin maksimal 600.
  - `--tlog-upload=false` untuk sign dan `--insecure-ignore-tlog` untuk verify. Tidak ada upload ke Rekor.
  - `SIGN_IMAGE_INSECURE_REGISTRY=1` hanya untuk uji dengan registry HTTP lokal.
- `docs/07-deployment/kunci-penandatanganan-offline.md` (baru): dua pasang kunci, aturan, mesin offline, media
  penyimpanan, pembuatan kunci, penandatanganan, rotasi, pencabutan, dan uji.

## Penyimpangan dari TASKS
- `TASKS.md` F3.08 menyebut "satu skema tanda tangan Ed25519 untuk paket dan image". `cosign` tidak membaca PKCS#8
  Ed25519 (`unsupported pem type: PRIVATE KEY`), jadi image memakai kunci ECDSA P-256 format cosign dan paket tetap
  Ed25519. Dua pasang kunci. Perlu disetujui pemilik.

## Uji (dengan kunci sekali pakai dan registry lokal `registry:2`)
| Kasus | Hasil |
|---|---|
| sign digest | lulus |
| verify dengan kunci yang benar | lulus |
| verify dengan kunci lain | ditolak (`invalid signature`) |
| verify image tanpa tanda tangan | ditolak (`no signatures found`) |
| sign dengan tag | ditolak |
| kunci izin 644 | ditolak |
| kunci format Ed25519 PKCS#8 | ditolak |
| kunci di dalam repo | ditolak (`kunci privat berada di dalam repo`) |
| pubkey dari kunci | lulus |

Kunci uji, registry, dan tag uji dihapus setelah uji. Tidak ada kunci produksi yang dibuat.

## Belum
1. **Alur image dari mesin offline.** `cosign sign` mengunggah tanda tangan ke registry. Dua opsi (`--upload=false`
   lalu unggah dari mesin online, atau penandatanganan dari mesin online dengan kunci di media terenkripsi) belum
   diuji dan belum diputuskan pemilik.
2. **Verifikasi image di deploy.** Belum ada pipeline atau server yang memverifikasi tanda tangan image. Baru skrip
   `verify` yang bisa dipakai manual.
3. **Pembuatan kunci produksi.** Dilakukan oleh pemegang kunci di mesin offline, bukan oleh agen.

## Lingkup yang tidak disentuh
- Kunci lisensi (`EDT1`): dikerjakan nanti, sesuai permintaan pemilik.
