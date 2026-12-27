#!/usr/bin/env python3
"""F1.06: tolak data pribadi di makro log Rust (UU PDP).

Memindai `tracing::{trace,debug,info,warn,error}!` dan `println!/eprintln!` di
`backend/` untuk field atau argumen bernama data pribadi (NIK, telepon, email,
alamat, sandi, token). Nilai yang dibungkus `pii::mask_*` diizinkan. Penanda
`// pii-log: allow — <alasan>` pada baris yang sama atau sebelumnya melewati temuan.

Keluar 1 bila ada temuan.
"""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
BACKEND = ROOT / "backend"
MACRO = re.compile(r"\b(?:tracing::)?(?:trace|debug|info|warn|error)!\s*\(|\b(?:e?println)!\s*\(")
SENSITIVE = re.compile(
    r"(?<![\w.])%?\??(?:nik|kk_number|phone|phone_number|email|to|recipient|address|address_line|"
    r"password|new_password|current_password|token|access_token|refresh_token|secret)\b"
)
ALLOW = "pii-log: allow"


def macro_body(text: str, start: int) -> str:
    depth = 0
    for index in range(start, len(text)):
        char = text[index]
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return text[start : index + 1]
    return text[start:]


def strip_strings(body: str) -> str:
    return re.sub(r'"(?:\\.|[^"\\])*"', '""', body)


def findings() -> list[str]:
    out: list[str] = []
    for path in sorted(BACKEND.rglob("*.rs")):
        if "target" in path.parts:
            continue
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        for match in MACRO.finditer(text):
            body = strip_strings(macro_body(text, match.end() - 1))
            # Arguments inside `mask_*(...)` are already masked.
            body = re.sub(r"mask_\w*\([^)]*\)", "masked", body)
            line_no = text.count("\n", 0, match.start()) + 1
            window = "\n".join(lines[max(0, line_no - 3) : line_no])
            if ALLOW in window:
                continue
            for hit in SENSITIVE.finditer(body):
                tail = body[hit.end() : hit.end() + 80]
                if "masked" in tail.split(",")[0]:
                    continue
                rel = path.relative_to(ROOT)
                out.append(f"{rel}:{line_no}: `{hit.group(0)}` di makro log")
    return out


def main() -> int:
    found = findings()
    for item in found:
        print(item)
    print(f"temuan: {len(found)}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
