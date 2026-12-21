"""Bangkitkan peta kapabilitas rute untuk UI nyata.

Sumber: literal rute backend (modul + inti) beserta metode HTTP-nya, dibaca dengan
parser berimbang yang sama seperti `real_routes.py`. UI memakai peta ini untuk
menyembunyikan tombol yang endpoint-nya belum ada, bukan menampilkannya lalu 404.

Keluaran: frontend/apps/web/src/lib/app/capabilities.ts
"""
import glob
import json
import os
import re

ROOT = 'backend/crates'
MAIN = 'backend/bins/edutren-server/src/main.rs'
OUT = 'frontend/apps/web/src/lib/app/capabilities.ts'
CORE = os.path.join(ROOT, 'edutren-core', 'src')

# `Router<AppState>` may be written with a full path (`axum::Router<AppState>`).
ROUTER_RE = re.compile(r'pub fn (\w+)\(\)\s*->\s*(?:\w+::)*Router<AppState>\s*\{')
NEST_RE = re.compile(r'\.nest\s*\(')


def read(path):
    return open(path, encoding='utf8').read()


def balanced(src, start):
    depth = 0
    for i in range(start, len(src)):
        if src[i] == '(':
            depth += 1
        elif src[i] == ')':
            depth -= 1
            if depth == 0:
                return src[start + 1:i], i
    return src[start + 1:], len(src) - 1


def brace(src, start):
    depth = 0
    for i in range(start, len(src)):
        if src[i] == '{':
            depth += 1
        elif src[i] == '}':
            depth -= 1
            if depth == 0:
                return src[start + 1:i]
    return src[start + 1:]


def parse_body(entry, body):
    # `.nest("/roles", a::roles().merge(b::ext()))` — a merge inside the nest argument
    # is already represented by that nest branch, so do not count it again at the root.
    nested_spans = []
    for nm in NEST_RE.finditer(body):
        start = nm.start() + body[nm.start():].index('(')
        args, end = balanced(body, start)
        nested_spans.append((start, end))
        pm = re.match(r'\s*"([^"]+)"\s*,?\s*(.*)', args, re.S)
        if not pm:
            continue
        expr = pm.group(2)
        cm = re.search(r'(?:([a-z_]+)::)?(\w+)\(\)', expr)
        if cm:
            entry['nests'].append((pm.group(1), cm.group(1) or '', cm.group(2)))
        # `.nest("/roles", a::roles().merge(b::ext()))` — the merge goes under the nest prefix.
        for mm in re.finditer(r'\.merge\(\s*(?:([a-z_]+)::)?(\w+)\(\)', expr):
            entry['nests'].append((pm.group(1), mm.group(1) or '', mm.group(2)))

    def nested(pos):
        return any(start <= pos <= end for start, end in nested_spans)

    for m in re.finditer(r'\.route\s*\(', body):
        if nested(m.start()):
            continue
        args, _ = balanced(body, m.start() + body[m.start():].index('('))
        pm = re.match(r'\s*"([^"]+)"\s*,?\s*(.*)', args, re.S)
        if not pm:
            continue
        expr = pm.group(2)
        methods = sorted(set(re.findall(r'\b(get|post|put|patch|delete)\s*\(', expr)))
        if not methods:
            methods = sorted(set(re.findall(r'routing::(get|post|put|patch|delete)', expr)))
        entry['routes'].append((pm.group(1), methods or ['get']))
    for cm in re.finditer(r'\.merge\(\s*(?:([a-z_]+)::)?(\w+)\(\)', body):
        if nested(cm.start()):
            continue
        entry['merges'].append((cm.group(1) or '', cm.group(2)))


def scan(paths):
    out = {}
    for p in paths:
        modname = os.path.splitext(os.path.basename(p))[0]
        if modname in ('lib', 'mod'):
            modname = ''
        src = read(p)
        for m in ROUTER_RE.finditer(src):
            body = brace(src, src.index('{', m.end() - 1))
            entry = out.setdefault((modname, m.group(1)), {'routes': [], 'nests': [], 'merges': []})
            parse_body(entry, body)
    return out


def expand(modname, fn, prefix, fns, seen):
    key = (modname, fn, prefix)
    if key in seen:
        return {}
    seen.add(key)
    spec = fns.get((modname, fn))
    if not spec:
        return {}
    out = {prefix + r: set(methods) for r, methods in spec['routes']}
    for pre, submod, sub in spec['nests']:
        for path, methods in expand(submod or modname, sub, prefix + pre, fns, seen).items():
            out.setdefault(path, set()).update(methods)
    for submod, sub in spec['merges']:
        for path, methods in expand(submod or modname, sub, prefix, fns, seen).items():
            out.setdefault(path, set()).update(methods)
    return out


def main():
    main_src = read(MAIN)
    mounts = []
    for m in NEST_RE.finditer(main_src):
        args, _ = balanced(main_src, m.start() + main_src[m.start():].index('('))
        pm = re.match(r'\s*"([^"]+)"\s*,?\s*(.*)', args, re.S)
        if not pm:
            continue
        cm = re.search(r'mod_([a-z_]+)::(\w+)\(\)', pm.group(2))
        if cm:
            mounts.append((pm.group(1), cm.group(1), cm.group(2)))
    mounts = sorted(set(mounts))

    routes = {}
    cache = {}
    for prefix, crate, fn in mounts:
        if crate not in cache:
            pattern = os.path.join(ROOT, 'modules', 'mod-' + crate.replace('_', '-'), 'src', '**', '*.rs')
            cache[crate] = scan(glob.glob(pattern, recursive=True))
        for path, methods in expand('', fn, '/api/v1' + prefix, cache[crate], set()).items():
            routes.setdefault(path, set()).update(methods)

    core_fns = {}
    for p in glob.glob(os.path.join(CORE, '**', '*.rs'), recursive=True):
        rel = os.path.relpath(p, CORE).replace('\\', '/')
        modname = '' if rel == 'lib.rs' else rel[:-3]
        if modname.endswith('/mod'):
            modname = modname[: -len('/mod')]
        src = read(p)
        for m in ROUTER_RE.finditer(src):
            body = brace(src, src.index('{', m.end() - 1))
            entry = core_fns.setdefault((modname, m.group(1)), {'routes': [], 'nests': [], 'merges': []})
            parse_body(entry, body)
    for path, methods in expand('', 'api_v1_router', '/api/v1', core_fns, set()).items():
        routes.setdefault(path, set()).update(methods)

    # normalisasi: trailiing slash -> tanpa slash; akar '/' -> prefix
    normalized = {}
    for path, methods in routes.items():
        key = path.rstrip('/') or '/api/v1'
        normalized.setdefault(key, set()).update(methods)

    # Tables readable through `/api/v1/rows`; edit/delete only when listed in
    # `UPDATABLE_TABLES` (child/transaction rows in `READ_ONLY_TABLES` are read-only).
    generic_src = read(os.path.join(ROOT, 'edutren-core', 'src', 'generic_crud.rs'))
    # `UPDATABLE_TABLES` sits between `const UPDATABLE_TABLES` and `const READ_ONLY_TABLES`;
    # `READ_ONLY_TABLES` between that const and the next comment/fn. Do not scan
    # the whole file: unit tests also hold ("table", "column") pairs.
    up_src = generic_src.split('const UPDATABLE_TABLES')[1].split('const READ_ONLY_TABLES')[0]
    rest = generic_src.split('const READ_ONLY_TABLES')[1]
    ro_src = rest.split('];', 1)[0]
    writable = set(re.findall(r'\("([a-z_]+)",\s*"([a-z_]+)"\)', up_src))
    readable_only = set(re.findall(r'\("([a-z_]+)",\s*"([a-z_]+)"\)', ro_src))
    generic = sorted(writable | readable_only)

    with open(OUT, 'w', encoding='utf8') as f:
        f.write('// Generated by tools/analysis/gen_ui_capabilities.py from the real backend routes.\n')
        f.write('// Do not edit by hand; rerun the script after routes/migrations change.\n')
        f.write('export const ROUTE_METHODS: Record<string, readonly string[]> = {\n')
        for path in sorted(normalized):
            methods = ','.join(f'"{m}"' for m in sorted(normalized[path]))
            f.write(f'\t"{path}": [{methods}],\n')
        f.write('};\n')
        f.write(
            '\n/**\n'
            ' * Does this endpoint support that method?\n'
            ' *\n'
            ' * Parameter segments (`{id}`, `{module}`, `{table}`, …) are matched as wildcards on\n'
            ' * both sides, so the concrete path `/rows/students/mod_students/123` matches the\n'
            ' * route pattern `/rows/{module}/{table}/{id}`.\n'
            ' */\n'
            'export function routeAllows(path: string, method: string): boolean {\n'
            '\tconst wanted = method.toLowerCase();\n'
            '\tconst target = normalizePath(path);\n'
            '\tfor (const [pattern, methods] of Object.entries(ROUTE_METHODS)) {\n'
            '\t\tif (!methods.includes(wanted)) continue;\n'
            '\t\tif (matches(target, normalizePath(pattern))) return true;\n'
            '\t}\n'
            '\treturn false;\n'
            '}\n'
            '\n'
            'function normalizePath(path: string): string[] {\n'
            '\tconst trimmed = path.split("?")[0]?.replace(/\\/$/, "") || "";\n'
            '\treturn trimmed.split("/").filter(Boolean);\n'
            '}\n'
            '\n'
            'function matches(target: string[], pattern: string[]): boolean {\n'
            '\tif (target.length !== pattern.length) return false;\n'
            '\treturn pattern.every((segment, index) =>\n'
            '\t\tsegment.startsWith("{") || target[index]?.startsWith("{") || segment === target[index],\n'
            '\t);\n'
            '}\n'
        )
        f.write('\n/** Generic path tables that have write routes (PATCH/DELETE) in the backend. */\n')
        f.write('export const GENERIC_WRITABLE_TABLES: Record<string, string> = {\n')
        for module, table in generic:
            if (module, table) in writable:
                f.write(f'\t"{table}": "{module}",\n')
        f.write('};\n')
        f.write('\n/** All tables readable through the generic path `/api/v1/rows`. */\n')
        f.write('export const GENERIC_READABLE_TABLES: Record<string, string> = {\n')
        for module, table in generic:
            f.write(f'\t"{table}": "{module}",\n')
        f.write('};\n')
        f.write(
            '\n/** The module that owns a generic path table (`null` when the table is not registered). */\n'
            'export function tableModule(table: string): string | null {\n'
            '\treturn GENERIC_READABLE_TABLES[table] ?? null;\n'
            '}\n'
        )
        f.write(
            '\n/** Generic path tables that may only be read (the counterpart of `READ_ONLY_TABLES`). */\n'
        )
        f.write('export const GENERIC_READ_ONLY_TABLES = new Set<string>([\n')
        for module, table in generic:
            if (module, table) not in writable:
                f.write(f'\t"{table}",\n')
        f.write(']);\n')
    print(f'rute: {len(normalized)} | tabel generik: {len(generic)} -> {OUT}')
    verbs = {}
    for methods in normalized.values():
        for m in methods:
            verbs[m] = verbs.get(m, 0) + 1
    print('metode:', verbs)


if __name__ == '__main__':
    main()
