"""Periksa konsistensi rencana implementasi (rencana menuju siap produksi).

Sumber:
- `docs/implementation-plan/00-MASTER-PLAN.md`: tabel fase `| F<n> | nama | ... |`.
- `docs/implementation-plan/TASKS.md`: tabel ringkas `| F<n>.<nn> | judul | F<n> | P0-P3 | S/M/L/XL | dependensi |`
  dan satu blok rinci `### F<n>.<nn> — ...` per tugas.
- `docs/implementation-plan/PROGRESS.md`: tabel status `| F<n>.<nn> | STATUS | bukti | catatan |`.

Memeriksa:
1. ID tugas unik, berformat `F<n>.<nn>`, dan awalannya sama dengan kolom fase.
2. Fase setiap tugas ada di master plan.
3. Setiap tugas punya blok rinci berisi "Kriteria selesai".
4. Dependensi ada dan tidak menunjuk ke fase yang lebih akhir.
5. Setiap tugas punya tepat satu baris status di PROGRESS dengan status sah.
6. Tugas DONE punya bukti (tautan task file) dan semua dependensinya DONE.

Pemakaian: python3 tools/analysis/check_plan.py   (keluar 1 bila ada masalah)
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PLAN_DIR = REPO / "docs" / "implementation-plan"
PLAN = PLAN_DIR / "00-MASTER-PLAN.md"
TASKS = PLAN_DIR / "TASKS.md"
PROGRESS = PLAN_DIR / "PROGRESS.md"

STATUSES = {"TODO", "IN_PROGRESS", "SEBAGIAN", "BLOCKED", "DONE"}
TASK_ID = re.compile(r"F(\d+)\.(\d{2})")


def rows(path: Path) -> list[list[str]]:
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line.startswith("|") and not re.fullmatch(r"\|[\s:|-]+\|", line):
            out.append([c.strip() for c in line.strip("|").split("|")])
    return out


def phase_num(task_id: str) -> int:
    return int(TASK_ID.fullmatch(task_id).group(1))


def main() -> int:
    problems: list[str] = []

    phases = {c[0] for c in rows(PLAN) if re.fullmatch(r"F\d+", c[0])}
    if not phases:
        problems.append("00-MASTER-PLAN.md tidak memuat tabel fase F<n>")

    tasks: dict[str, dict] = {}
    for c in rows(TASKS):
        if not TASK_ID.fullmatch(c[0]):
            continue
        if len(c) < 6:
            problems.append(f"{c[0]}: baris ringkas TASKS.md kurang kolom")
            continue
        tid, phase, deps = c[0], c[2], c[5]
        if tid in tasks:
            problems.append(f"{tid} ganda di TASKS.md")
        if f"F{phase_num(tid)}" != phase:
            problems.append(f"{tid}: kolom fase {phase} tidak cocok dengan ID")
        if phase not in phases:
            problems.append(f"{tid}: fase {phase} tidak ada di master plan")
        tasks[tid] = {
            "deps": [d for d in re.findall(r"F\d+\.\d{2}", deps)],
            "priority": c[3],
        }

    text = TASKS.read_text(encoding="utf-8")
    blocks = dict(re.findall(r"^### (F\d+\.\d{2}) — .*?\n(.*?)(?=^### |\Z)", text, re.M | re.S))
    for tid in tasks:
        block = blocks.get(tid)
        if block is None:
            problems.append(f"{tid} tidak punya blok rinci di TASKS.md")
        elif "Kriteria selesai" not in block:
            problems.append(f"{tid}: blok rinci tanpa 'Kriteria selesai'")
    for tid in blocks:
        if tid not in tasks:
            problems.append(f"blok rinci {tid} tidak ada di tabel ringkas")

    for tid, info in tasks.items():
        for dep in info["deps"]:
            if dep not in tasks:
                problems.append(f"{tid} bergantung pada {dep} yang tidak ada")
            elif phase_num(dep) > phase_num(tid):
                problems.append(f"{tid} bergantung pada {dep} di fase lebih akhir")

    status: dict[str, tuple[str, str]] = {}
    if PROGRESS.exists():
        for c in rows(PROGRESS):
            if TASK_ID.fullmatch(c[0]) and len(c) >= 3:
                if c[0] in status:
                    problems.append(f"{c[0]} ganda di PROGRESS.md")
                status[c[0]] = (c[1], c[2])
    else:
        problems.append("PROGRESS.md belum ada")

    for tid, info in tasks.items():
        if tid not in status:
            problems.append(f"{tid} tidak punya baris status di PROGRESS.md")
            continue
        st, evidence = status[tid]
        if st not in STATUSES:
            problems.append(f"{tid}: status '{st}' tidak sah")
        if st == "DONE":
            if not re.search(r"\]\(\.\./tasks/\d{10}_[A-Z0-9_]+\.md\)", evidence):
                problems.append(f"{tid}: DONE tanpa tautan task file")
            for dep in info["deps"]:
                if status.get(dep, ("",))[0] != "DONE":
                    problems.append(f"{tid}: DONE padahal dependensi {dep} belum DONE")
    for tid in status:
        if tid not in tasks:
            problems.append(f"{tid} ada di PROGRESS.md tetapi tidak ada di TASKS.md")

    done = sum(1 for s, _ in status.values() if s == "DONE")
    print(f"fase: {len(phases)}; tugas: {len(tasks)}; DONE: {done}")
    for p in problems:
        print("MASALAH:", p)
    print("OK" if not problems else f"{len(problems)} masalah")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
