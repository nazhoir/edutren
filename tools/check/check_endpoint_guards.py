"""Gerbang CI: endpoint tulis baru wajib punya baris harapan otorisasi.

Membandingkan `tools/analysis/out/endpoints.json` (hasil `inventory.py`) dengan
`tools/check/endpoint_guards.json`. Gagal bila ada endpoint tulis baru yang
belum tercatat, endpoint yang tercatat ber-guard kehilangan guard-nya, atau
endpoint tulis tanpa audit.

Pemakaian:
  python tools/analysis/inventory.py
  python tools/check/check_endpoint_guards.py
  python tools/check/check_endpoint_guards.py --write   # update the baseline after review
"""
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
INVENTORY = REPO / "tools" / "analysis" / "out" / "endpoints.json"
BASELINE = REPO / "tools" / "check" / "endpoint_guards.json"
GENERIC_CRUD = REPO / "backend" / "crates" / "edutren-core" / "src" / "generic_crud.rs"
REFS_SOURCE = REPO / "backend" / "crates" / "edutren-core" / "src" / "refs.rs"


def generic_rows_guard() -> dict:
    """Periksa sumber jalur generik: setiap metode tulis wajib ber-guard baris + audit.

    Guard (`require_row_permission(..., true)`: `Manage` atau izin tabel di `row_grants.rs`)
    diperiksa di handler publik yang dipanggil router; audit diperiksa di handler **atau** `*_impl` pasangannya,
    karena penulisan dan audit dipusatkan di `create_impl`/`update_impl`/`delete_impl`
    (jalur approval memakai fungsi yang sama). Audit harus ada di dalam badan fungsi,
    bukan sekadar di berkas.
    """
    try:
        source = GENERIC_CRUD.read_text(encoding="utf-8")
    except FileNotFoundError:
        return {"role": "-", "audit": False}

    def body_of(name: str) -> str:
        start = source.find(f"async fn {name}(")
        if start < 0:
            return ""
        nxt = source.find("\nasync fn ", start + 1)
        if nxt < 0:
            nxt = source.find("\npub fn ", start + 1)
        if nxt < 0:
            nxt = source.find("\n/// ", start + 1)
        return source[start : nxt if nxt >= 0 else len(source)]

    pairs = (
        ("create_row_generic", "create_impl"),
        ("update_row_generic", "update_impl"),
        ("delete_row_generic", "delete_impl"),
    )
    guarded = all("require_row_permission(&auth, &module, &table, true)?" in body_of(handler) for handler, _ in pairs)
    audited = all(
        "AuditRecorder::record(" in body_of(handler) or "AuditRecorder::record(" in body_of(impl)
        for handler, impl in pairs
    )
    return {"role": "ROLE" if guarded else "-", "audit": audited}


GENERIC_ROWS = generic_rows_guard()


def endpoint_key(row: dict) -> str:
    return f"{row['method']} {row['prefix']}{row['path']}"


def current_writes() -> dict[str, dict]:
    rows = json.loads(INVENTORY.read_text(encoding="utf-8"))
    writes = {
        endpoint_key(row): {"role": row["role"], "audit": row["audit"]}
        for row in rows
        if row["writes"]
    }
    # `inventory.py` sweeps module routes; the generic `/rows` path lives in the core. This row
    # is checked here so removing its guard/audit still fails the gate.
    writes["POST /api/v1/rows/{module}/{table}"] = GENERIC_ROWS
    writes["PATCH /api/v1/rows/{module}/{table}/{id}"] = GENERIC_ROWS
    writes["DELETE /api/v1/rows/{module}/{table}/{id}"] = GENERIC_ROWS
    return writes


def current_reads() -> list[dict]:
    """Endpoint GET terautentikasi beserta guard-nya.

    Gerbang ini menjaga temuan "147 GET hanya login+scope": setiap GET yang butuh
    token wajib punya pemeriksaan izin (`ROLE`/`STEP`) atau guard portal (`PORTAL`
    dari `portal_self::actor`/`staff_actor`). Rute publik (tanpa `AuthContext`) tidak masuk daftar.
    """
    rows = json.loads(INVENTORY.read_text(encoding="utf-8"))
    return [
        {"key": endpoint_key(row), "role": row["role"]}
        for row in rows
        if row["method"] == "GET" and row["auth"]
    ]


def check_reads(current: list[dict]) -> list[str]:
    problems = [
        f"GET tanpa guard izin: {row['key']} (handler hanya memeriksa login + scope)"
        for row in current
        if row["role"] == "-"
    ]
    # The core picker reference (`/refs`) is not part of the module inventory.
    if not REFS_SOURCE.exists():
        problems.append("jalur rujukan /api/v1/refs hilang dari inti")
    return problems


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
    # Every write endpoint must be audited (handler or the gateway `module_guard`).
    for key, value in current.items():
        if not value["audit"]:
            problems.append(f"endpoint tulis tanpa audit: {key}")
    for key in expected:
        if key not in current:
            problems.append(
                f"endpoint baseline hilang dari kode: {key}; perbarui baseline bila memang dihapus"
            )

    guarded = sum(value["role"] != "-" for value in current.values())
    reads = current_reads()
    read_problems = check_reads(reads)
    problems.extend(read_problems)
    guarded_reads = sum(row["role"] != "-" for row in reads)
    print(f"endpoint tulis: {len(current)}; baseline: {len(expected)}; ber-guard: {guarded}")
    print(f"endpoint baca: {len(reads)}; ber-guard: {guarded_reads}")
    for problem in problems:
        print("MASALAH:", problem)
    print("OK" if not problems else f"{len(problems)} masalah")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
