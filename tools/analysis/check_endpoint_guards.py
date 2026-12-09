"""Gerbang CI: endpoint tulis baru wajib punya baris harapan otorisasi.

Membandingkan `tools/analysis/out/endpoints.json` (hasil `inventory.py`) dengan
`tools/analysis/endpoint_guards.json`. Gagal bila ada endpoint tulis baru yang
belum tercatat, atau endpoint yang tercatat ber-guard kehilangan guard-nya.

Pemakaian:
  python tools/analysis/inventory.py
  python tools/analysis/check_endpoint_guards.py
  python tools/analysis/check_endpoint_guards.py --write   # perbarui baseline setelah ditinjau
"""
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
INVENTORY = REPO / "tools" / "analysis" / "out" / "endpoints.json"
BASELINE = REPO / "tools" / "analysis" / "endpoint_guards.json"


def endpoint_key(row: dict) -> str:
    return f"{row['method']} {row['prefix']}{row['path']}"


def current_writes() -> dict[str, dict]:
    rows = json.loads(INVENTORY.read_text(encoding="utf-8"))
    return {
        endpoint_key(row): {"role": row["role"], "audit": row["audit"]}
        for row in rows
        if row["writes"]
    }


def main() -> int:
    if not INVENTORY.exists():
        print(f"MASALAH: {INVENTORY} belum ada; jalankan inventory.py lebih dulu")
        return 1
    current = current_writes()

    if "--write" in sys.argv:
        BASELINE.write_text(
            json.dumps(dict(sorted(current.items())), indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
        print(f"baseline ditulis: {len(current)} endpoint tulis -> {BASELINE.name}")
        return 0

    if not BASELINE.exists():
        print(f"MASALAH: baseline belum ada: {BASELINE}")
        return 1
    expected = json.loads(BASELINE.read_text(encoding="utf-8"))

    problems: list[str] = []
    for key, value in current.items():
        if key not in expected:
            problems.append(
                f"endpoint tulis baru belum punya baris harapan otorisasi: {key} "
                f"(role={value['role']}); tinjau guard-nya lalu jalankan --write"
            )
        elif expected[key]["role"] != "-" and value["role"] == "-":
            problems.append(
                f"guard hilang: {key} (baseline {expected[key]['role']}, sekarang -)"
            )
    for key in expected:
        if key not in current:
            problems.append(
                f"endpoint baseline hilang dari kode: {key}; perbarui baseline bila memang dihapus"
            )

    guarded = sum(value["role"] != "-" for value in current.values())
    print(f"endpoint tulis: {len(current)}; baseline: {len(expected)}; ber-guard: {guarded}")
    for problem in problems:
        print("MASALAH:", problem)
    print("OK" if not problems else f"{len(problems)} masalah")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
