"""Bangkitkan katalog kolom aman untuk PATCH generik data master.

Sumber: `CREATE TABLE` dan `ALTER TABLE ... ADD COLUMN` di migrasi (sumber kebenaran).
`module_facts.json` tidak memuat semua tabel (mis. ppdb_*, pos_*), jadi tidak dipakai.

Keluaran: backend/crates/postren-core/src/writable_columns.rs
"""
import glob
import re

MIGRATIONS = sorted(glob.glob('backend/migrations/*.sql'))
OUT = 'backend/crates/postren-core/src/writable_columns.rs'

SYSTEM = {'id', 'scope_type', 'scope_id', 'created_at', 'updated_at'}
DENY_NAMES = {
    'status', 'state', 'stage', 'current_step', 'pin_hash', 'fingerprint_hash',
    'bridge_token_ciphertext', 'validation_token', 'qr_token', 'pdf_bytes',
    'token_version', 'password_hash', 'password',
}
TABLE_RE = re.compile(r'CREATE TABLE\s+(?:IF NOT EXISTS\s+)?([a-z_][a-z0-9_]*)\s*\(', re.I)
ALTER_RE = re.compile(r'ALTER TABLE\s+(?:IF EXISTS\s+)?([a-z_][a-z0-9_]*)', re.I)
ADD_RE = re.compile(r'ADD COLUMN\s+(?:IF NOT EXISTS\s+)?([a-z_][a-z0-9_]*)', re.I)
CONSTRAINT_WORDS = {
    'constraint', 'primary', 'unique', 'check', 'foreign', 'exclude', 'like',
}


def balanced(text: str, start: int) -> str:
    depth = 0
    for i in range(start, len(text)):
        if text[i] == '(':
            depth += 1
        elif text[i] == ')':
            depth -= 1
            if depth == 0:
                return text[start + 1:i]
    return text[start + 1:]


def deny(column: str) -> bool:
    if column in SYSTEM or column in DENY_NAMES:
        return True
    if column.endswith('_minor'):   # uang lewat endpoint transaksi/aksi
        return True
    if column.endswith('_hash') or column.endswith('_token'):
        return True
    if column.endswith('_by_user_id') or column.endswith('_by'):
        return True
    if column.endswith('_sha256'):
        return True
    if column.endswith('_at'):      # stempel waktu; tanggal bisnis memakai *_on/_date
        return True
    return False


def columns_of(body: str):
    # pisahkan definisi kolom pada tingkat kurung teratas
    parts, depth, current = [], 0, []
    for ch in body:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            parts.append(''.join(current))
            current = []
        else:
            current.append(ch)
    parts.append(''.join(current))

    out = []
    for part in parts:
        lines = [line.strip() for line in part.strip().splitlines() if line.strip()]
        for line in lines:
            match = re.match(r'([a-z_][a-z0-9_]*)\b', line, re.I)
            if not match:
                break
            name = match.group(1).lower()
            if name in CONSTRAINT_WORDS:
                break
            out.append(name)
            break
    return out


def main():
    tables = {}
    for path in MIGRATIONS:
        src = open(path, encoding='utf8').read()
        for match in TABLE_RE.finditer(src):
            name = match.group(1).lower()
            body = balanced(src, match.end() - 1)
            tables.setdefault(name, [])
            for column in columns_of(body):
                if column not in tables[name]:
                    tables[name].append(column)
        for match in ALTER_RE.finditer(src):
            name = match.group(1).lower()
            statement_end = src.find(';', match.end())
            statement = src[match.end(): statement_end if statement_end != -1 else len(src)]
            tables.setdefault(name, [])
            for added in ADD_RE.finditer(statement):
                column = added.group(1).lower()
                if column not in tables[name]:
                    tables[name].append(column)

    out_tables = {}
    for name, columns in tables.items():
        allowed = sorted(c for c in columns if not deny(c) and re.fullmatch(r'[a-z_][a-z0-9_]*', c))
        if allowed:
            out_tables[name] = allowed

    with open(OUT, 'w', encoding='utf8') as f:
        f.write('// Dibangkitkan oleh tools/analysis/gen_writable_columns.py dari migrasi.\n')
        f.write('// Daftar kolom yang boleh diubah lewat PATCH generik (allowlist), per tabel.\n')
        f.write('// Kolom sistem, scope, status alur, uang (*_minor), rahasia, token, dan stempel waktu tidak masuk.\n\n')
        f.write('pub const WRITABLE_COLUMNS: &[(&str, &[&str])] = &[\n')
        for name in sorted(out_tables):
            cols = ', '.join(f'"{c}"' for c in out_tables[name])
            f.write(f'    ("{name}", &[{cols}]),\n')
        f.write('];\n\n')
        f.write("/// Kolom yang boleh diubah untuk sebuah tabel, atau `None` bila tabel tidak terdaftar.\n")
        f.write("pub fn writable_columns(table: &str) -> Option<&'static [&'static str]> {\n")
        f.write('    WRITABLE_COLUMNS\n')
        f.write('        .iter()\n')
        f.write('        .find(|(name, _)| *name == table)\n')
        f.write('        .map(|(_, columns)| *columns)\n')
        f.write('}\n')
    print(f'tabel: {len(tables)} | terdaftar: {len(out_tables)} -> {OUT}')


if __name__ == '__main__':
    main()
