#!/usr/bin/env python3
"""F2.07 — gerbang bahasa (K-52): URL, identifier kode, dan kode galat berbahasa Inggris.

Yang diperiksa:
  1. segmen rute web (`frontend/apps/web/src/routes`, tanpa grup `(...)` dan parameter `[...]`);
  2. segmen path API (`/api/v1/...`) di kode backend dan di `module_manifests.json`;
  3. kode galat: argumen pertama pemanggilan `AppError::<fn>("KODE", ...)` di backend.

Kata Indonesia dicocokkan per segmen (dipisah `-`, `_`, `.`). Pengecualian hanya untuk istilah baku yang
tercantum di `lang_gate_allow.json` lengkap dengan alasannya. Kode galat dari kolom data (CHECK/enum
di migrasi) tidak diperiksa karena nilainya tersimpan dan tidak boleh diubah lewat migrasi lama.

Keluaran: `OK` (exit 0) atau daftar temuan (exit 1).
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ALLOW_FILE = Path(__file__).with_name("lang_gate_allow.json")

# Kata Indonesia yang tidak boleh muncul di URL atau kode galat. Daftar ini sengaja memuat kosakata
# domain pendidikan dan administrasi; tambahkan kata baru di sini bila muncul di rute/kode.
ID_WORDS = {
    "yayasan", "lembaga", "pegawai", "siswa", "murid", "guru", "wali", "akademik", "keuangan", "kursus",
    "absensi", "nilai", "ujian", "tagihan", "pembayaran", "bayar", "jadwal", "kelas", "pengguna", "peran",
    "laporan", "pengaturan", "cuti", "gaji", "penggajian", "perpustakaan", "inventaris", "aset", "surat",
    "pengumuman", "berkas", "kartu", "pendaftaran", "daftar", "rapor", "santri", "asrama", "kitab",
    "halaqah", "pengajuan", "tugas", "soal", "materi", "sekolah", "kampus", "dosen", "mahasiswa",
    "tahun", "gelombang", "kenaikan", "tidak", "gagal", "sudah", "belum", "wajib",
    "akun", "sandi", "masuk", "keluar", "hapus", "ubah", "tambah", "buat", "simpan", "cetak", "unduh",
    "unggah", "pesan", "pemberitahuan", "kunjungan", "surat", "sk", "yudisium", "mutasi", "kepegawaian",
    "penilaian", "perizinan", "izin", "bantuan", "beasiswa", "kas", "beli", "jual", "pembelian",
    "penjualan", "gudang", "stok", "pinjam", "pengembalian", "denda", "pelanggaran", "kedisiplinan",
    "rencana", "kegiatan", "ekstrakurikuler", "prestasi", "rujukan", "kehadiran", "lulus", "ijazah",
}

# Istilah baku yang dipertahankan (tidak diterjemahkan) dengan alasan tertulis di lang_gate_allow.json.
# Tidak ada di sini kecuali tercantum di berkas pengecualian.


def load_allow() -> dict[str, str]:
    if not ALLOW_FILE.exists():
        return {}
    data = json.loads(ALLOW_FILE.read_text(encoding="utf-8"))
    return {entry["term"]: entry["reason"] for entry in data.get("terms", [])}


def words_of(segment: str) -> list[str]:
    return [w for w in re.split(r"[-_.]", segment.lower()) if w]


def check_segment(segment: str, allow: dict[str, str]) -> list[str]:
    hits = []
    for word in words_of(segment):
        if word in allow:
            continue
        if word in ID_WORDS:
            hits.append(word)
    return hits


def web_routes() -> list[tuple[str, str]]:
    base = ROOT / "frontend/apps/web/src/routes"
    out = []
    if not base.exists():
        return out
    for path in base.rglob("*"):
        if not path.is_dir():
            continue
        rel = path.relative_to(base)
        for seg in rel.parts:
            if seg.startswith("(") or seg.startswith("[") or seg.startswith("+"):
                continue
            out.append((f"frontend/apps/web/src/routes/{rel}", seg))
    return out


API_PATH = re.compile(r"/api/v1/[A-Za-z0-9_\-/{}.]+")


def api_paths() -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for rs in (ROOT / "backend/crates").rglob("*.rs"):
        if "/target/" in str(rs):
            continue
        text = rs.read_text(encoding="utf-8", errors="replace")
        for m in API_PATH.finditer(text):
            for seg in m.group(0).split("/"):
                if seg and not seg.startswith("{") and seg not in ("api", "v1"):
                    out.append((str(rs.relative_to(ROOT)), seg))
    manifest = ROOT / "backend/crates/edutren-core/src/module_manifests.json"
    if manifest.exists():
        data = json.loads(manifest.read_text(encoding="utf-8"))

        def walk(node):
            if isinstance(node, dict):
                for key, value in node.items():
                    if key in ("path", "route", "href", "url") and isinstance(value, str):
                        for seg in value.split("/"):
                            if seg and not seg.startswith("{") and seg not in ("api", "v1"):
                                out.append((str(manifest.relative_to(ROOT)), seg))
                    walk(value)
            elif isinstance(node, list):
                for item in node:
                    walk(item)

        walk(data)
    return out


ERROR_CALL = re.compile(r'AppError::[a-z_]+\(\s*"([A-Z][A-Z0-9_]*)"')


def error_codes() -> list[tuple[str, str]]:
    out = []
    for rs in (ROOT / "backend/crates").rglob("*.rs"):
        if "/target/" in str(rs):
            continue
        text = rs.read_text(encoding="utf-8", errors="replace")
        for m in ERROR_CALL.finditer(text):
            out.append((str(rs.relative_to(ROOT)), m.group(1)))
    return out


def main() -> int:
    allow = load_allow()
    findings: list[str] = []
    for where, seg in web_routes():
        for w in check_segment(seg, allow):
            findings.append(f"RUTE  {where}: '{seg}' memuat '{w}'")
    for where, seg in api_paths():
        for w in check_segment(seg, allow):
            findings.append(f"PATH  {where}: '{seg}' memuat '{w}'")
    seen = set()
    for where, code in error_codes():
        for w in check_segment(code, allow):
            key = (where, code)
            if key in seen:
                continue
            seen.add(key)
            findings.append(f"KODE  {where}: '{code}' memuat '{w}'")

    if findings:
        print("\n".join(sorted(set(findings))))
        print(f"temuan: {len(set(findings))}")
        return 1
    print("OK: rute, path API, dan kode galat berbahasa Inggris")
    return 0


if __name__ == "__main__":
    sys.exit(main())
