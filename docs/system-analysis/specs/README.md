# Spesifikasi Manifest Modul (v1)

Lokasi tetap skema: `docs/system-analysis/specs/`.

| Berkas | Isi |
|---|---|
| `module-manifest.schema.json` | Skema JSON (Draft 2020-12) manifest satu modul, `$id` `https://edutren.id/schemas/module-manifest/1.json`. |
| `module-group.schema.json` | Skema grup modul (`bundle`/`suite`), `$id` `https://edutren.id/schemas/module-group/1.json`. |
| `validate_manifests.py` | Validator skema + semantik; keluar 1 bila ada galat. |
| `examples/` | Seluruh manifest contoh yang ada di repo (3 modul, 1 konektor, 1 modul sidecar, 2 grup). |

## Menjalankan

```
pip install jsonschema
python docs/system-analysis/specs/validate_manifests.py
```

Validator dijalankan CI (job `analysis`, `.github/workflows/ci.yml`). Direktori bawaan adalah `examples/`; bila kelak manifest dipasang di lokasi lain, jalankan validator dengan direktori itu dan tambahkan langkahnya ke CI.

## Kebijakan versi

1. `manifest_version` adalah bilangan bulat dan dikunci `const` pada skema: manifest v1 hanya sah terhadap skema v1.
2. Perubahan yang tidak kompatibel wajib menaikkan versi: buat `module-manifest.schema.json` generasi berikutnya dengan `$id` baru (`.../2.json`), kunci `manifest_version` ke 2, dan tambahkan bagian "Migrasi v1 -> v2" di berkas ini (field baru/berubah, contoh sebelum-sesudah, cara mengubah manifest lama).
3. Perubahan kompatibel (deskripsi, contoh, atau `enum` yang diperluas) tidak menaikkan versi.
4. Manifest contoh harus diperbarui bersama skema; CI menolak manifest yang tidak lolos validasi.
