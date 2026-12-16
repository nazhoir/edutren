# WP-4.1 — Benchmark runtime (T-294)

- Tanggal: 2026-12-15
- Milestone: M4 (Runtime Linux & distribusi)
- Task: T-294 — gerbang keputusan sidecar
- Status: **BLOCKED** — harness siap, angka belum ada karena butuh host Linux (Ubuntu 24.04 / Debian 13) dengan systemd dan Podman rootless.

## 1. Tujuan

Mengukur RSS, koneksi DB, waktu mulai, dan latensi untuk empat varian runtime, lalu memutuskan apakah **unit runtime gabungan** menjadi bawaan sidecar (dokumen 11 §8):

| Varian | Arti |
|---|---|
| `embedded` | semua modul di dalam proses `postren.service` |
| `units` | gateway + 33 unit `postren-module@<kode>.service` terpisah |
| `unit-group` | gateway + satu unit gabungan (mis. `postren-module@keuangan.service` melayani 5 modul) |
| `container` | unit runtime `isolation: container` (Podman rootless) |

## 2. Artefak

`infra/loadtest/bench-runtime.sh` — satu perintah per varian, hasil JSON `infra/loadtest/bench-<varian>.json`.

```bash
export DATABASE_URL=...            # hanya dipakai menghitung koneksi, tidak dicetak
infra/loadtest/bench-runtime.sh embedded
infra/loadtest/bench-runtime.sh units
infra/loadtest/bench-runtime.sh unit-group UNIT=postren-module@keuangan.service
infra/loadtest/bench-runtime.sh container CONTAINER=postren
```

Definisi angka yang dicatat (semua terukur, bukan perkiraan):

- `startup_ms` — dari `systemctl restart`/`podman restart` sampai `GET /health/ready` menjawab 200 (polling 100 ms).
- `rss_mib` — jumlah RSS semua proses dalam cgroup unit (cgroup v2 `cgroup.procs`); untuk container, RSS proses `State.Pid`.
- `db_connections` — `pg_stat_activity` untuk database saat ini dengan `usename LIKE 'postren%'`, diukur 10 detik setelah siap.
- `http_p95_ms` — `p95` `http_req_duration` dari `infra/loadtest/k6-smoke.js` (`k6 run --summary-export`).
- Lingkungan ikut dicatat: `uname -r`, `PRETTY_NAME`, `systemctl --version`, `podman --version`.

Urutan wajib: jalankan tiap varian **3 kali**, ambil median; catat juga beban DB (`shared_buffers`, jumlah tenant) agar angka sebanding.

## 3. Hasil

Belum ada. Tabel diisi setelah harness dijalankan pada host Linux target.

| Varian | Distro | startup_ms | rss_mib | db_connections | http_p95_ms | Catatan |
|---|---|---|---|---|---|---|
| embedded | Ubuntu 24.04 | — | — | — | — | belum diukur |
| units (33) | Ubuntu 24.04 | — | — | — | — | belum diukur |
| unit-group | Ubuntu 24.04 | — | — | — | — | belum diukur |
| container | Ubuntu 24.04 | — | — | — | — | belum diukur |
| embedded | Debian 13 | — | — | — | — | belum diukur |
| units (33) | Debian 13 | — | — | — | — | belum diukur |
| unit-group | Debian 13 | — | — | — | — | belum diukur |
| container | Debian 13 | — | — | — | — | belum diukur |

## 4. Keputusan

**Belum diambil.** Kriteria penerimaan T-294 menuntut angka; keputusan "unit gabungan menjadi bawaan sidecar" baru ditulis setelah tabel §3 terisi. Prasyarat keputusan yang sudah pasti dari kode: unit gabungan hanya boleh untuk modul bertingkat kepercayaan sama (T-293), dan `Runner` memilih driver dari penempatan, bukan dari kode modul (T-292).

## 5. Batasan (jujur)

- Mesin pengembangan adalah Windows 11: tidak ada systemd, tidak ada `SO_PEERCRED`, Podman berjalan di VM — angka dari sini tidak mewakili server sekolah dan sengaja **tidak** dicatat.
- Harness butuh root (membaca cgroup unit, `systemctl restart`), `psql`, `curl`, `python3`; `k6` opsional (bila tidak ada, `http_p95_ms` = `null`).
- Harness mengukur proses, bukan beban multi-tenant: latensi memakai `k6-smoke.js` (jalur baca publik) agar aman dijalankan pada data nyata.
- `units` memakai unit yang **sedang berjalan** (`--state=running`); pastikan 33 unit modul aktif sebelum mengukur.

## 6. Gate

| Perintah | Hasil |
|---|---|
| `bash -n infra/loadtest/bench-runtime.sh` (Git Bash) | 0 |
| jalankan 4 varian di Ubuntu 24.04 + Debian 13 | **belum** — butuh host Linux |
