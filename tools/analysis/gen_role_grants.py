#!/usr/bin/env python3
"""Hasilkan cermin `ROLE_GRANTS` backend ke FE (K-53 P1-4).

Membaca `backend/crates/edutren-core/src/permissions.rs` lalu menulis ulang
blok `ROLES` di `frontend/apps/web/src/lib/shared/core/permissions.ts` agar
daftar `grants` tiap peran identik dengan backend. Deskripsi, label, dan atribut
lain dipertahankan.

Pemakaian:
  python3 tools/analysis/gen_role_grants.py           # tulis ulang
  python3 tools/analysis/gen_role_grants.py --check   # exits 1 when stale
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RS = ROOT / "backend/crates/edutren-core/src/permissions.rs"
TS = ROOT / "frontend/apps/web/src/lib/shared/core/permissions.ts"


def camel_to_snake(name: str) -> str:
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).upper()


def backend_grants() -> dict[str, list[str]]:
    src = RS.read_text()
    start = src.index("pub const ROLE_GRANTS")
    end = src.index("];", start)
    block = src[start:end]
    out: dict[str, list[str]] = {}
    for code, body in re.findall(r'\(\s*"([A-Z_]+)",\s*&\[([^\]]*)\]', block, re.S):
        perms = [camel_to_snake(p) for p in re.findall(r"\bPermission::(\w+)", body)]
        # Alias tokens (e.g. BENDAHARA, KASIR) do not override canonical roles.
        if code not in out:
            out[code] = list(dict.fromkeys(perms))
    return out


def format_grants(perms: list[str]) -> str:
    if not perms:
        return "[]"
    return "[" + ", ".join(f'"{p}"' for p in perms) + "]"


def patch_ts(ts: str, be: dict[str, list[str]]) -> tuple[str, list[str]]:
    changed: list[str] = []
    # ADMIN and other admin aliases: the `const ADMIN: Permission[] = [...]` block.
    admin = be.get("ADMIN", [])
    ts, n = re.subn(
        r"const ADMIN: Permission\[\] = \[.*?\];",
        "const ADMIN: Permission[] = " + format_grants(admin) + ";",
        ts,
        count=1,
        flags=re.S,
    )
    if n == 0:
        raise SystemExit("blok const ADMIN tidak ditemukan")
    changed.append("ADMIN")

    # Backend alias token → canonical FE role (old tokens are still accepted by the backend).
    aliases = {
        "INSTITUTION_ADMIN": "ADMIN",
        "FOUNDATION_ADMIN": "ADMIN",
        "BENDAHARA": "TREASURER",
        "SDM": "HR",
        "HEAD": "PRINCIPAL",
        "KEPALA": "PRINCIPAL",
        "BK": "COUNSELOR",
        "GURU": "TEACHER",
        "PUBLISHER": "HUMAS",
        "KASIR": "CASHIER",
    }

    def role_block(match: re.Match[str]) -> str:
        block = match.group(0)
        code = match.group(1)
        canonical = aliases.get(code, code)
        target = be.get(canonical)
        if target is None:
            return block
        new_grants = format_grants(target)
        updated = re.sub(
            r"(grants: )(?:\[[^\]]*\]|\w+)(,)",
            lambda g: g.group(1) + new_grants + g.group(2),
            block,
            count=1,
            flags=re.S,
        )
        if updated != block:
            changed.append(code)
        return updated

    out = re.sub(
        r'\{\n\t\tcode: "([A-Z_]+)",(.*?)\n\t\}',
        role_block,
        ts,
        flags=re.S,
    )
    return out, changed


def main() -> int:
    be = backend_grants()
    ts = TS.read_text()
    new, changed = patch_ts(ts, be)
    if "--check" in sys.argv:
        # `biome check --write` formats arrays as multi-line; compare after
        # normalizing spaces/newlines so `--check` does not fail falsely.
        def norm(text: str) -> str:
            text = re.sub(r"\s+", " ", text)
            text = re.sub(r"\[\s+|\s+\]", lambda m: "[" if m.group(0)[0] == "[" else "]", text)
            return re.sub(r"\s*,\s*\]", "]", text).strip()

        if norm(new) != norm(ts):
            print("ROLE_GRANTS FE basi; jalankan: python3 tools/analysis/gen_role_grants.py")
            print("Peran berubah:", ", ".join(changed))
            return 1
        print("ROLE_GRANTS FE sinkron dengan backend.")
        return 0
    TS.write_text(new)
    print("Diperbarui:", ", ".join(changed) or "(tidak ada)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
