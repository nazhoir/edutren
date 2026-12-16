"""Inventaris rute nyata (modul + inti).

Rute dihitung dari literal `.route("...")`, prefiks `.nest("...")` (diparse dengan
penyeimbangan tanda kurung agar tahan `.layer(...)` bertingkat), dan `.merge(...)`
di dalam router crate, termasuk sub-router `pub mod x;`.

Keluaran: tools/analysis/out/real_routes.json
"""
import glob
import json
import os
import re

ROOT = 'backend/crates'
MAIN = 'backend/bins/postren-server/src/main.rs'
OUT = 'tools/analysis/out/real_routes.json'

ROUTER_RE = re.compile(r'pub fn (\w+)\(\)\s*->\s*Router<AppState>\s*\{')
CALL_RE = re.compile(r'(?:([a-z_]+)::)?(\w+)\(\)')


def read(path):
    return open(path, encoding='utf8').read()


def balanced(src, start):
    """Kembalikan isi kurung mulai `start` (indeks '(' awal) beserta indeks penutup."""
    depth = 0
    for i in range(start, len(src)):
        c = src[i]
        if c == '(':
            depth += 1
        elif c == ')':
            depth -= 1
            if depth == 0:
                return src[start + 1:i], i
    return src[start + 1:], len(src) - 1


def block_body(src, start):
    """Isi blok `{ ... }` mulai indeks '{' awal."""
    return balanced(src.replace('{', '(', 0).replace('}', ')', 0), start)[0] if False else _brace(src, start)


def _brace(src, start):
    depth = 0
    for i in range(start, len(src)):
        c = src[i]
        if c == '{':
            depth += 1
        elif c == '}':
            depth -= 1
            if depth == 0:
                return src[start + 1:i]
    return src[start + 1:]


def nests_in(body):
    out = []
    for m in re.finditer(r'\.nest\s*\(', body):
        args, _ = balanced(body, m.start() + body[m.start():].index('('))
        # args = '"prefix", inner'
        pm = re.match(r'\s*"([^"]+)"\s*,?\s*(.*)', args, re.S)
        if not pm:
            continue
        prefix, inner = pm.group(1), pm.group(2)
        cm = CALL_RE.search(inner)
        if cm:
            out.append((prefix, cm.group(1) or '', cm.group(2)))
    return out


def merges_in(body):
    return [(m.group(1) or '', m.group(2))
            for m in re.finditer(r'\.merge\(\s*(?:([a-z_]+)::)?(\w+)\(\)', body)]


def parse_routers(paths):
    out = {}
    for p in paths:
        modname = os.path.splitext(os.path.basename(p))[0]
        if modname in ('lib', 'mod'):
            modname = ''
        src = read(p)
        for m in ROUTER_RE.finditer(src):
            open_brace = src.index('{', m.end() - 1)
            body = _brace(src, open_brace)
            entry = out.setdefault((modname, m.group(1)), {'routes': [], 'nests': [], 'merges': []})
            entry['routes'] += re.findall(r'\.route\(\s*"([^"]+)"', body)
            entry['nests'] += nests_in(body)
            entry['merges'] += merges_in(body)
    return out


def expand(modname, fn, prefix, fns, seen):
    key = (modname, fn, prefix)
    if key in seen:
        return set()
    seen.add(key)
    spec = fns.get((modname, fn))
    if not spec:
        return set()
    out = {prefix + r for r in spec['routes']}
    for pre, submod, sub in spec['nests']:
        out |= expand(submod or modname, sub, prefix + pre, fns, seen)
    for submod, sub in spec['merges']:
        out |= expand(submod or modname, sub, prefix, fns, seen)
    return out


def main():
    main_src = read(MAIN)
    mounts = []
    for m in re.finditer(r'\.nest\s*\(', main_src):
        args, _ = balanced(main_src, m.start() + main_src[m.start():].index('('))
        pm = re.match(r'\s*"([^"]+)"\s*,?\s*(.*)', args, re.S)
        if not pm:
            continue
        cm = re.search(r'mod_([a-z_]+)::(\w+)\(\)', pm.group(2))
        if cm:
            mounts.append((pm.group(1), cm.group(1), cm.group(2)))
    mounts = sorted(set(mounts))

    per_prefix = {}
    all_routes = set()
    cache = {}
    for prefix, crate, fn in mounts:
        if crate not in cache:
            pattern = os.path.join(ROOT, 'modules', 'mod-' + crate.replace('_', '-'), 'src', '**', '*.rs')
            cache[crate] = parse_routers(glob.glob(pattern, recursive=True))
        routes = expand('', fn, prefix, cache[crate], set())
        per_prefix[prefix] = sorted(routes)
        all_routes |= routes
    module_count = len(all_routes)

    core_root = os.path.join(ROOT, 'postren-core', 'src')
    core_files = glob.glob(os.path.join(core_root, '**', '*.rs'), recursive=True)
    core_fns = {}
    for p in core_files:
        rel = os.path.relpath(p, core_root).replace('\\', '/')
        modname = '' if rel == 'lib.rs' else rel[:-3]
        if modname.endswith('/mod'):
            modname = modname[: -len('/mod')]
        src = read(p)
        for m in ROUTER_RE.finditer(src):
            body = _brace(src, src.index('{', m.end() - 1))
            entry = core_fns.setdefault((modname, m.group(1)), {'routes': [], 'nests': [], 'merges': []})
            entry['routes'] += re.findall(r'\.route\(\s*"([^"]+)"', body)
            entry['nests'] += nests_in(body)
            entry['merges'] += merges_in(body)
    core_routes = expand('', 'api_v1_router', '', core_fns, set())
    per_prefix['(core)'] = sorted(core_routes)
    all_routes |= core_routes

    json.dump(
        {'mounts': mounts, 'per_prefix': per_prefix, 'all': sorted(all_routes)},
        open(OUT, 'w', encoding='utf8'),
        indent=1,
    )
    print(f'rute modul: {module_count} | rute inti: {len(core_routes)} | total: {len(all_routes)}')
    for prefix, crate, fn in mounts:
        print(f'  {prefix:24} {crate:22} {fn:16} {len(per_prefix[prefix])} rute')
    print(f'  {"(core)":24} {"postren-core":22} {"api_v1_router":16} {len(core_routes)} rute')


if __name__ == '__main__':
    main()
