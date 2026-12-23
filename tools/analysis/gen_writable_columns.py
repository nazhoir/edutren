"""Bangkitkan katalog kolom aman untuk PATCH generik data master.

Sumber: `CREATE TABLE`, `ALTER TABLE ... ADD/DROP COLUMN`, `DROP TABLE`, dan `DROP SCHEMA`
di migrasi (sumber kebenaran), dibaca berurutan.
`module_facts.json` tidak memuat semua tabel (mis. ppdb_*, pos_*), jadi tidak dipakai.

Keluaran: backend/crates/edutren-core/src/writable_columns.rs
"""
import glob
import re

MIGRATIONS = sorted(glob.glob('backend/migrations/*.sql'))
OUT = 'backend/crates/edutren-core/src/writable_columns.rs'

SYSTEM = {'id', 'scope_type', 'scope_id', 'created_at', 'updated_at'}
DENY_NAMES = {
    'status', 'state', 'stage', 'current_step', 'pin_hash', 'fingerprint_hash',
    'bridge_token_ciphertext', 'validation_token', 'qr_token', 'pdf_bytes',
    'token_version', 'password_hash', 'password', 'secret_enc',
    # K-53 P2-2: money/quota/balance columns without the `_minor` suffix that are computed by
    # module handlers. Changing them through the generic PATCH breaks balance/bill invariants.
    'budget', 'score', 'quantity', 'fine_amount', 'quota_days', 'used_days',
    'total_sks', 'sks', 'total_weight', 'weight', 'price', 'cost', 'amount',
    'balance', 'paid_total', 'total_paid', 'paid_amount', 'quota', 'remaining',
    'used_quota', 'counter', 'version', 'revision', 'is_active', 'is_published',
    'is_locked', 'is_closed', 'archived', 'void', 'voided', 'verified',
    'published_at', 'is_default', 'is_primary', 'is_verified', 'locked',
    # Marks a BK session's origin from a Violation Point referral; only set by the outbox worker.
    'source_ref',
    # Subject catalog link and distribution; only set by the catalog and distribution endpoints.
    'catalog_key', 'shown_in', 'grade_hours',
    # Which billing item and period a bill came from; only set when bills are issued.
    'billing_item_id', 'billing_period',
}
# K-53 P2-4: archive/historical and platform-internal tables that must not have a generic write path.
LEGACY_TABLES = {
    # Old archive; the active source is `core_domain_bindings`.
    'core_workspace_domains',
    # Platform-internal encrypted config and version state (superadmin routes only).
    'core_platform_config',
    'core_version_state',
}
TABLE_RE = re.compile(r'CREATE TABLE\s+(?:IF NOT EXISTS\s+)?(?:[a-z_][a-z0-9_]*\.)?([a-z_][a-z0-9_]*)\s*\(', re.I)
ALTER_RE = re.compile(r'ALTER TABLE\s+(?:IF EXISTS\s+)?(?:[a-z_][a-z0-9_]*\.)?([a-z_][a-z0-9_]*)', re.I)
ADD_RE = re.compile(r'ADD COLUMN\s+(?:IF NOT EXISTS\s+)?([a-z_][a-z0-9_]*)', re.I)
DROP_COLUMN_RE = re.compile(r'DROP COLUMN\s+(?:IF EXISTS\s+)?([a-z_][a-z0-9_]*)', re.I)
DROP_TABLE_RE = re.compile(r'DROP TABLE\s+(?:IF EXISTS\s+)?(?:[a-z_][a-z0-9_]*\.)?([a-z_][a-z0-9_]*)', re.I)
DROP_SCHEMA_RE = re.compile(r'DROP SCHEMA\s+(?:IF EXISTS\s+)?([a-z_][a-z0-9_]*)', re.I)
SET_SCHEMA_RE = re.compile(r'ALTER TABLE\s+(?:IF EXISTS\s+)?(?:[a-z_][a-z0-9_]*\.)?([a-z_][a-z0-9_]*)\s+SET SCHEMA\s+([a-z_][a-z0-9_]*)', re.I)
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
    if column.endswith('_minor'):   # money goes through transaction/action endpoints
        return True
    if column.endswith(('_amount', '_score', '_quantity', '_sks', '_days', '_weight')) and column not in {
        'entry_year', 'period',
    }:
        return True
    if column.endswith('_quota'):
        return True
    if column.endswith('_hash') or column.endswith('_token'):
        return True
    if column.endswith('_by_user_id') or column.endswith('_by'):
        return True
    if column.endswith('_sha256'):
        return True
    if column.endswith('_at'):      # timestamps; business dates use *_on/_date
        return True
    return False


def columns_of(body: str):
    # split column definitions at the top parenthesis level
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
    schema_of = {}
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
            for dropped in DROP_COLUMN_RE.finditer(statement):
                column = dropped.group(1).lower()
                if column in tables[name]:
                    tables[name].remove(column)
        for match in SET_SCHEMA_RE.finditer(src):
            schema_of[match.group(1).lower()] = match.group(2).lower()
        for match in DROP_TABLE_RE.finditer(src):
            tables.pop(match.group(1).lower(), None)
        for match in DROP_SCHEMA_RE.finditer(src):
            schema = match.group(1).lower()
            for name in [t for t, sch in schema_of.items() if sch == schema]:
                tables.pop(name, None)

    out_tables = {}
    for name, columns in tables.items():
        if name in LEGACY_TABLES:
            continue
        allowed = sorted(c for c in columns if not deny(c) and re.fullmatch(r'[a-z_][a-z0-9_]*', c))
        if allowed:
            out_tables[name] = allowed

    with open(OUT, 'w', encoding='utf8') as f:
        f.write('// Generated by tools/analysis/gen_writable_columns.py from the migrations.\n')
        f.write('// Columns that may be changed through the generic PATCH (allowlist), per table.\n')
        f.write('// System, scope, workflow status, money (*_minor), secret, token, and timestamp columns are excluded.\n\n')
        f.write('pub const WRITABLE_COLUMNS: &[(&str, &[&str])] = &[\n')
        for name in sorted(out_tables):
            cols = ', '.join(f'"{c}"' for c in out_tables[name])
            f.write(f'    ("{name}", &[{cols}]),\n')
        f.write('];\n\n')
        f.write("/// Columns that may be changed for a table, or `None` when the table is not registered.\n")
        f.write("pub fn writable_columns(table: &str) -> Option<&'static [&'static str]> {\n")
        f.write('    WRITABLE_COLUMNS\n')
        f.write('        .iter()\n')
        f.write('        .find(|(name, _)| *name == table)\n')
        f.write('        .map(|(_, columns)| *columns)\n')
        f.write('}\n')
    print(f'tabel: {len(tables)} | terdaftar: {len(out_tables)} -> {OUT}')


if __name__ == '__main__':
    main()
