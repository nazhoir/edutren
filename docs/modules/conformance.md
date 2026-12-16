# Konformansi Modul

Dibangkitkan `python tools/analysis/check_module_conformance.py` (T-205). Jangan sunting manual. Modul yang gagal tidak boleh diterbitkan ke katalog.

Ringkasan: **36/36 modul lulus**.

| Modul | Tabel | Rute | manifest | sync | table_parity | permission | write_guard | write_audit | openapi | rls | money | fk_privacy | ui |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| [academic](./academic.md) | 46 | 69 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [accounting](./accounting.md) | 6 | 11 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [appraisals](./appraisals.md) | 2 | 7 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [approvals](./approvals.md) | 4 | 7 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [assets](./assets.md) | 4 | 6 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [attendance](./attendance.md) | 1 | 4 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [blog](./blog.md) | 2 | 5 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [boarding](./boarding.md) | 14 | 18 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [cbt](./cbt.md) | 8 | 18 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [counseling](./counseling.md) | 12 | 19 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [courses](./courses.md) | 10 | 11 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [elearning](./elearning.md) | 7 | 12 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [employees](./employees.md) | 5 | 5 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [expenses](./expenses.md) | 1 | 4 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [federation](./federation.md) | 3 | 9 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [id_cards](./id_cards.md) | 2 | 6 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [industry](./industry.md) | 4 | 10 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [inventory](./inventory.md) | 3 | 8 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [invoicing](./invoicing.md) | 6 | 12 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [journal](./journal.md) | 4 | 11 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [letters](./letters.md) | 5 | 4 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [library](./library.md) | 5 | 11 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [lppm_activities](./lppm_activities.md) | 4 | 10 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [payroll](./payroll.md) | 4 | 13 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [pddikti_connector](./pddikti_connector.md) | 3 | 9 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [pos](./pos.md) | 11 | 3 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [quality_assurance](./quality_assurance.md) | 7 | 17 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [recruitment](./recruitment.md) | 1 | 4 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [repository](./repository.md) | 2 | 8 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [sign](./sign.md) | 1 | 6 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [student_affairs](./student_affairs.md) | 7 | 16 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [students](./students.md) | 4 | 7 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [teaching_modules](./teaching_modules.md) | 1 | 5 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [time_off](./time_off.md) | 3 | 8 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [wallet](./wallet.md) | 5 | 16 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |
| [website](./website.md) | 3 | 12 | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK | OK |

## Butir Pemeriksaan

- `manifest` — Manifest ada dan lolos skema v1
- `sync` — Manifest sama dengan hasil bangkitan kode
- `table_parity` — data.tables sama dengan tabel milik modul di migrasi
- `permission` — Setiap guard rute punya izin di manifest
- `write_guard` — Setiap endpoint tulis ber-guard
- `write_audit` — Setiap endpoint tulis teraudit gateway
- `openapi` — OpenAPI modul sesuai manifest (api_prefix + permissions)
- `rls` — Setiap tabel ber-tenant punya ENABLE + FORCE RLS
- `money` — Tidak ada kolom uang pecahan
- `fk_privacy` — FK lintas modul hanya ke tabel public/core
- `ui` — Modul punya konfigurasi UI generik
