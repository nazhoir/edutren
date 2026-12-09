"""Periksa konsistensi rencana implementasi terhadap TASKS.md.

Memeriksa:
1. Setiap T-xxx di TASKS.md muncul di tabel WP 00-MASTER-PLAN.md (T-290 boleh dua kali: bagian A/B).
2. Tidak ada T-xxx di master plan yang tidak ada di TASKS.md.
3. Dependensi T-xxx tidak menunjuk ke tugas yang dijadwalkan di milestone lebih akhir.
4. Setiap WP di master plan ada di PROGRESS.md.

Pemakaian: python tools/analysis/check_plan.py   (keluar 1 bila ada masalah)
"""
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TASKS = REPO / "docs" / "system-analysis" / "TASKS.md"
PLAN = REPO / "docs" / "implementation-plan" / "00-MASTER-PLAN.md"
PROGRESS = REPO / "docs" / "implementation-plan" / "PROGRESS.md"
ALLOWED_SPLIT = {"T-290"}

TID = re.compile(r"T-(\d{3})")
RANGE = re.compile(r"T-(\d{3})\s*(?:…|\.\.\.?)\s*T-(\d{3})")


def expand(cell: str) -> list[str]:
    ids: list[str] = []
    for a, b in RANGE.findall(cell):
        ids += [f"T-{n:03d}" for n in range(int(a), int(b) + 1)]
    cell = RANGE.sub("", cell)
    ids += [f"T-{n}" for n in TID.findall(cell)]
    return ids


def parse_tasks() -> dict[str, list[str]]:
    tasks: dict[str, list[str]] = {}
    for line in TASKS.read_text(encoding="utf-8").splitlines():
        cols = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cols) >= 7 and re.fullmatch(r"T-\d{3}", cols[0]):
            tasks[cols[0]] = expand(cols[5])
    return tasks


def parse_plan() -> tuple[dict[str, int], dict[str, list[str]], list[str]]:
    milestone_of: dict[str, int] = {}
    seen: dict[str, list[str]] = {}
    wps: list[str] = []
    for line in PLAN.read_text(encoding="utf-8").splitlines():
        cols = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cols) >= 3 and re.fullmatch(r"WP-\d+\.\d+", cols[0]) and re.fullmatch(r"M\d+", cols[1]):
            wps.append(cols[0])
            m = int(cols[1][1:])
            for t in expand(cols[2]):
                seen.setdefault(t, []).append(cols[0])
                milestone_of[t] = min(milestone_of.get(t, m), m)
    return milestone_of, seen, wps


def main() -> int:
    tasks = parse_tasks()
    milestone_of, seen, wps = parse_plan()
    plan_m = {wp: int(m) for wp, m in re.findall(r"^\|\s*(WP-\d+\.\d+)\s*\|\s*M(\d+)\s*\|", PLAN.read_text(encoding="utf-8"), re.M)}
    milestone_of_all = {t: [plan_m[w] for w in ws] for t, ws in seen.items()}
    problems: list[str] = []

    for t in sorted(tasks):
        if t not in seen:
            problems.append(f"{t} tidak dijadwalkan di WP mana pun")
        elif len(seen[t]) > 1 and t not in ALLOWED_SPLIT:
            problems.append(f"{t} muncul di beberapa WP: {seen[t]}")
    for t in sorted(seen):
        if t not in tasks:
            problems.append(f"{t} ada di master plan tetapi tidak ada di TASKS.md")
    for t, deps in tasks.items():
        if t not in milestone_of:
            continue
        for d in deps:
            # tugas terbagi (ALLOWED_SPLIT): dependensi dipenuhi oleh bagian terakhirnya
            m_t = max(milestone_of_all[t]) if t in ALLOWED_SPLIT else milestone_of[t]
            if d in milestone_of and milestone_of[d] > m_t:
                problems.append(f"{t} (M{m_t}) bergantung pada {d} (M{milestone_of[d]})")

    if PROGRESS.exists():
        progress = PROGRESS.read_text(encoding="utf-8")
        for wp in wps:
            if not re.search(rf"\|\s*{re.escape(wp)}\s*\|", progress):
                problems.append(f"{wp} tidak ada di PROGRESS.md")
    else:
        problems.append("PROGRESS.md belum ada")

    print(f"tugas di TASKS.md: {len(tasks)}; tugas terjadwal: {len(seen)}; WP: {len(wps)}")
    for p in problems:
        print("MASALAH:", p)
    print("OK" if not problems else f"{len(problems)} masalah")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
