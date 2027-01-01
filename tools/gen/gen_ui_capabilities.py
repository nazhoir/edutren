"""Bangkitkan peta kapabilitas rute untuk UI nyata.

Sumber: literal rute backend (modul + inti) beserta metode HTTP-nya, dibaca dengan
parser berimbang. UI memakai peta ini untuk menyembunyikan tombol yang endpoint-nya belum ada, bukan menampilkannya lalu 404.

Keluaran: frontend/apps/web/src/lib/app/capabilities.ts
"""
import glob
import json
import os
import re

ROOT = 'backend/crates'
MAIN = 'backend/bins/edutren-server/src/main.rs'
OUT = 'frontend/apps/web/src/lib/app/capabilities.ts'
ADAPTER = 'frontend/apps/web/src/lib/app/adapter.ts'
CORE = os.path.join(ROOT, 'edutren-core', 'src')
# Core routes are assembled in edutren-api from these crates (module names stay unique).
CORE_DIRS = [os.path.join(ROOT, c, 'src') for c in ('edutren-core', 'edutren-identity', 'edutren-module-gateway', 'edutren-api')]
COLUMNS_RE = re.compile(r'\(\s*"([a-z0-9_]+)",\s*&\[([^\]]*)\]')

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
        for hm in re.finditer(r'\b(post|patch|put|delete)\s*\(\s*((?:\w+::)*\w+)', expr):
            entry['handlers'].append((pm.group(1), hm.group(1), hm.group(2)))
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
            entry = out.setdefault((modname, m.group(1)), {'routes': [], 'handlers': [], 'nests': [], 'merges': []})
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


def expand_handlers(modname, fn, prefix, fns, seen):
    """Like `expand`, but yields `(path, method, handler)`, the handler with its file module."""
    key = (modname, fn, prefix)
    if key in seen:
        return
    seen.add(key)
    spec = fns.get((modname, fn))
    if not spec:
        return
    for path, method, handler in spec['handlers']:
        yield prefix + path, method, handler if '::' in handler else f'{modname}::{handler}'
    for pre, submod, sub in spec['nests']:
        yield from expand_handlers(submod or modname, sub, prefix + pre, fns, seen)
    for submod, sub in spec['merges']:
        yield from expand_handlers(submod or modname, sub, prefix, fns, seen)


def by_module(paths):
    out = {}
    for p in sorted(paths):
        name = os.path.splitext(os.path.basename(p))[0]
        if name == 'mod':
            name = os.path.basename(os.path.dirname(p))
        key = '' if name == 'lib' else name
        out[key] = out.get(key, '') + '\n' + read(p)
    return out


def find(pattern, files, first):
    """First match in the file module `first`, then in the crate's other files."""
    for modname in sorted(files, key=lambda name: (name != first, name)):
        m = re.search(pattern, files[modname])
        if m:
            return m, files[modname]
    return None, ''


def struct_fields(name, files, home):
    """`(JSON name, required)` per field of a request struct, `None` when it takes any shape."""
    m, src = find(r'struct ' + name + r'\s*\{', files, home)
    if not m:
        return None
    before = src[:m.start()].rsplit('}', 1)[-1]
    if 'rename_all' in before:
        return None
    out, attrs = [], ''
    for line in brace(src, m.end() - 1).split('\n'):
        line = line.strip()
        # An attribute may run over several lines.
        if line.startswith('#') or attrs.count('[') > attrs.count(']'):
            attrs += line
            continue
        fm = re.match(r'(?:pub(?:\([a-z]+\))?\s+)?(\w+):\s*(.+?),?$', line)
        if line.startswith('//') or not fm:
            continue
        if 'flatten' in attrs:
            inner = struct_fields(re.findall(r'\w+', fm.group(2))[-1], files, home)
            if inner is None:
                return None
            out += inner
        else:
            renamed = re.search(r'rename\s*=\s*"([^"]+)"', attrs)
            aliases = re.findall(r'alias\s*=\s*"([^"]+)"', attrs)
            needed = not (fm.group(2).startswith('Option<') or 'default' in attrs)
            # The form uses the column name, which is the alias when there is one.
            out.append((renamed.group(1) if renamed else fm.group(1), needed and not aliases))
            out += [(alias, needed) for alias in aliases]
        attrs = ''
    return out


def body_fields(handler, files):
    """The fields a handler reads from its JSON body, or `None` when that cannot be told."""
    home, name = handler.split('::')[-2:]
    m, src = find(r'fn ' + name + r'\s*\(', files, home)
    if not m:
        return None
    args, _ = balanced(src, m.end() - 1)
    jm = re.search(r':\s*(?:\w+::)*Json<\s*(?:\w+::)*(\w+)\s*>', args)
    if jm:
        return struct_fields(jm.group(1), files, home)
    if 'Json' in args or 'Multipart' in args:
        return None
    # No body, or an optional one read by `edutren_core::input::note_in_body`.
    body = brace(src, src.index('{', m.end()))
    return [(name, False) for name in re.findall(r'note_in_body\(&\w+,\s*"(\w+)"', body)]


# Role groups of the older `require_roles` guard that equal one permission.
ROLE_GROUPS = {'ADMIN_ROLES': 'MANAGE'}


def screaming(name):
    return re.sub(r'(?<!^)(?=[A-Z])', '_', name).upper()


def write_guard(handler, files):
    """Permissions of which one is enough to call a handler, or `None` when that cannot be told.

    Only a guard every call passes counts: one at the top level of the handler, not one inside
    an `if` or a `match`.
    """
    home, name = handler.split('::')[-2:]
    m, src = find(r'fn ' + name + r'\s*\(', files, home)
    if not m:
        return None
    body = brace(src, src.index('{', balanced(src, m.end() - 1)[1]))
    for gm in re.finditer(r'\brequire_(permission|any_permission|roles)\(', body):
        before = body[:gm.start()]
        if before.count('{') != before.count('}'):
            continue
        args, _ = balanced(body, gm.end() - 1)
        if gm.group(1) == 'roles':
            group = ROLE_GROUPS.get(args.split(',')[-1].strip())
            return [group] if group else None
        named = re.findall(r'Permission::(\w+)', args)
        # `require_permission(..).or_else(..)` accepts more than the first permission.
        after = body[gm.start() + len(gm.group(0)) + len(args) + 1:].lstrip()
        if not named or after.startswith('.or_else'):
            return None
        return sorted({screaming(one) for one in named})
    return None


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
    sources = {}
    bodies = {}
    guards = {}

    def add_bodies(found, files):
        for path, method, handler in found:
            guard = write_guard(handler, files)
            if guard:
                guards.setdefault(path.rstrip('/'), {})[method] = guard
            if method == 'delete':
                continue
            fields = body_fields(handler, files)
            if fields is not None:
                bodies[(path.rstrip('/'), method)] = sorted(set(fields))

    for prefix, crate, fn in mounts:
        if crate not in cache:
            pattern = os.path.join(ROOT, 'modules', 'mod-' + crate.replace('_', '-'), 'src', '**', '*.rs')
            files = glob.glob(pattern, recursive=True)
            cache[crate] = scan(files)
            sources[crate] = by_module(files)
        for path, methods in expand('', fn, '/api/v1' + prefix, cache[crate], set()).items():
            routes.setdefault(path, set()).update(methods)
        add_bodies(expand_handlers('', fn, '/api/v1' + prefix, cache[crate], set()), sources[crate])

    core_fns = {}
    core_files = [p for d in CORE_DIRS for p in glob.glob(os.path.join(d, '**', '*.rs'), recursive=True)]
    for p in core_files:
        rel = os.path.relpath(p, next(d for d in CORE_DIRS if p.startswith(d + os.sep))).replace('\\', '/')
        modname = '' if rel == 'lib.rs' else rel[:-3]
        if modname.endswith('/mod'):
            modname = modname[: -len('/mod')]
        src = read(p)
        for m in ROUTER_RE.finditer(src):
            body = brace(src, src.index('{', m.end() - 1))
            entry = core_fns.setdefault((modname, m.group(1)), {'routes': [], 'handlers': [], 'nests': [], 'merges': []})
            parse_body(entry, body)
    for path, methods in expand('', 'api_v1_router', '/api/v1', core_fns, set()).items():
        routes.setdefault(path, set()).update(methods)
    add_bodies(expand_handlers('', 'api_v1_router', '/api/v1', core_fns, set()), by_module(core_files))

    # normalisasi: trailiing slash -> tanpa slash; akar '/' -> prefix
    normalized = {}
    for path, methods in routes.items():
        key = path.rstrip('/') or '/api/v1'
        normalized.setdefault(key, set()).update(methods)

    # Tables readable through `/api/v1/rows`; edit/delete only when listed in
    # `UPDATABLE_TABLES` (child/transaction rows in `READ_ONLY_TABLES` are read-only).
    generic_src = read(os.path.join(ROOT, 'edutren-core', 'src', 'generic_crud.rs'))
    # Read each const on its own. Do not scan the whole file: unit tests also hold
    # ("table", "column") pairs.
    def const_body(name):
        return generic_src.split(f'const {name}:')[1].split('];', 1)[0]

    def pairs(name):
        return set(re.findall(r'\(\s*"([a-z_]+)",\s*"([a-z0-9_]+)",?\s*\)', const_body(name)))

    writable = pairs('UPDATABLE_TABLES')
    readable_only = pairs('READ_ONLY_TABLES')
    not_creatable = pairs('NOT_CREATABLE')
    # Only the conditions on the row's own status can be shown before saving.
    status_locks = re.findall(
        r'\(\s*"([a-z0-9_]+)",\s*&\[([^\]]*)\],\s*"t\.status IN \(([^)]*)\)",\s*"([^"]*)"',
        const_body('EDITABLE_WHILE'),
    )
    delete_locks = re.findall(
        r'\(\s*"([a-z0-9_]+)",\s*"t\.status IN \(([^)]*)\)",\s*"([^"]*)"',
        const_body('DELETABLE_WHILE'),
    )
    # The status steps of plain records (`status_steps.rs`): module, permissions, and next statuses.
    steps_src = read(os.path.join(ROOT, 'edutren-core', 'src', 'status_steps.rs'))
    shared_steps = {
        name: body for name, body in re.findall(r'const (\w+): &\[\(&str, &\[&str\]\)\] = &\[(.*?)\];', steps_src, re.S)
    }
    status_steps = []
    for entry in re.findall(r'\n    StatusSteps \{\n(.*?)\n    \},', steps_src, re.S):
        steps = entry.split('steps:', 1)[1]
        steps = shared_steps.get(steps.strip().rstrip(','), steps)
        status_steps.append((
            re.search(r'table: "(\w+)"', entry).group(1),
            re.search(r'module: "(\w+)"', entry).group(1),
            sorted(screaming(one) for one in re.findall(r'Permission::(\w+)', entry)),
            [
                (first, re.findall(r'"([A-Z_]+)"', rest))
                for first, rest in re.findall(r'\(\s*"([A-Z_]+)",\s*&\[([^\]]*)\]', steps)
            ],
        ))
    # Who besides the admin uses the generic path (`row_grants.rs`).
    grants_src = read(os.path.join(ROOT, 'edutren-core', 'src', 'row_grants.rs'))
    row_grants = {}
    for entry in re.findall(r'\n    RowGrant \{\n(.*?)\n    \},', grants_src, re.S):
        module = re.search(r'module: "(\w+)"', entry).group(1)
        listed = lambda name: [
            screaming(one)
            for one in re.findall(r'Permission::(\w+)', re.search(rf'{name}: &\[(.*?)\]', entry, re.S).group(1))
        ]
        for table in re.findall(r'"(\w+)"', re.search(r'tables: &\[(.*?)\]', entry, re.S).group(1)):
            if (module, table) not in writable | readable_only:
                raise SystemExit(f'row_grants.rs: {module}/{table} is not a generic table')
            if listed('write') and (module, table) not in writable:
                raise SystemExit(f'row_grants.rs: {module}/{table} cannot be written')
            row_grants[table] = (listed('read'), listed('write'), 'office: true' in entry)
    generic = sorted(writable | readable_only)

    with open(OUT, 'w', encoding='utf8') as f:
        f.write('// Generated by tools/gen/gen_ui_capabilities.py from the real backend routes.\n')
        f.write('// Do not edit by hand; rerun the script after routes/migrations change.\n')
        f.write('export const ROUTE_METHODS: Record<string, readonly string[]> = {\n')
        for path in sorted(normalized):
            methods = ','.join(f'"{m}"' for m in sorted(normalized[path]))
            f.write(f'\t"{path}": [{methods}],\n')
        f.write('};\n')
        f.write(
            '\n/** Per write route the permissions of which one is enough; routes with another kind of\n'
            ' * guard are left out. */\n'
            'export const ROUTE_PERMISSIONS: Record<\n\tstring,\n\tRecord<string, readonly string[]>\n> = {\n'
        )
        for path in sorted(guards):
            by_method = ', '.join(
                f'{m}: [' + ', '.join(f'"{one}"' for one in guards[path][m]) + ']'
                for m in sorted(guards[path])
            )
            f.write(f'\t"{path}": {{ {by_method} }},\n')
        f.write('};\n')
        f.write(
            '\n/** Permissions of the route a call to `path` would reach, when they are known. */\n'
            'export function routePermissions(\n\tpath: string,\n\tmethod: string,\n): readonly string[] | undefined {\n'
            '\tconst wanted = method.toLowerCase();\n'
            '\tconst target = normalizePath(path);\n'
            '\tfor (const [pattern, methods] of Object.entries(ROUTE_PERMISSIONS)) {\n'
            '\t\tif (methods[wanted] && matches(target, normalizePath(pattern))) return methods[wanted];\n'
            '\t}\n'
            '\treturn undefined;\n'
            '}\n'
        )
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
            '\t// A placeholder asked for never matches a fixed segment: `/invoicing/{id}` is not `/invoicing/export`.\n'
            '\treturn pattern.every(\n'
            '\t\t(segment, index) => segment.startsWith("{") || segment === target[index],\n'
            '\t);\n'
            '}\n'
        )
        # Only the endpoints a form posts to; `adapter.ts` maps them per table.
        forms = set(re.findall(r'"(/api/v1/[^"]+)"', read(ADAPTER)))
        f.write(
            '\n/**\n'
            ' * Body fields the form endpoints read, keyed by method and path. The server ignores any\n'
            ' * other field without an error, so a form must not offer it.\n'
            ' */\n'
        )
        f.write('export const BODY_FIELDS: Record<string, readonly string[]> = {\n')
        shown = [
            (f'{method} {path}', fields)
            for (path, method), fields in sorted(bodies.items())
            if (path[: -len('/{id}')] if method == 'patch' and path.endswith('/{id}') else path) in forms
        ]
        for key, fields in shown:
            f.write(f'\t"{key}": [' + ','.join(f'"{name}"' for name, _ in fields) + '],\n')
        f.write('};\n')
        f.write('\n/** The fields of `BODY_FIELDS` that must be present; checked against the forms by a test. */\n')
        f.write('export const BODY_REQUIRED: Record<string, readonly string[]> = {\n')
        for key, fields in shown:
            if any(needed for _, needed in fields):
                f.write(f'\t"{key}": [' + ','.join(f'"{name}"' for name, needed in fields if needed) + '],\n')
        f.write('};\n')
        f.write(
            '\n/** What the row actions may send: every write route on one row. For a test only. */\n'
            'export const ACTION_BODY: Record<\n\tstring,\n\t{ reads: readonly string[]; needs: readonly string[] }\n> = {\n'
        )
        for (path, method), fields in sorted(bodies.items()):
            if '/{id}' in path:
                names = [json.dumps([name for name, _ in fields]), json.dumps([name for name, needed in fields if needed])]
                f.write(f'\t"{method} {path}": {{ reads: {names[0]}, needs: {names[1]} }},\n')
        f.write('};\n')
        f.write('\n/** Generic path tables that have write routes (PATCH/DELETE) in the backend. */\n')
        f.write('export const GENERIC_WRITABLE_TABLES: Record<string, string> = {\n')
        for module, table in generic:
            if (module, table) in writable:
                f.write(f'\t"{table}": "{module}",\n')
        f.write('};\n')
        # `writable_columns.rs` is the allowlist the server checks; run gen_writable_columns.py first.
        columns = {
            table: re.findall(r'"([a-z0-9_]+)"', names)
            for table, names in COLUMNS_RE.findall(read(os.path.join(CORE, 'writable_columns.rs')))
        }
        f.write('\n/** Columns the generic path accepts per table; any other column is refused with a 422. */\n')
        f.write('export const GENERIC_WRITABLE_COLUMNS: Record<string, readonly string[]> = {\n')
        for module, table in generic:
            if (module, table) in writable:
                names = ','.join(f'"{c}"' for c in columns.get(table, []))
                f.write(f'\t"{table}": [{names}],\n')
        f.write('};\n')
        f.write('\n/** Generic path tables whose rows are only added by a module action, so there is no add form. */\n')
        f.write('export const GENERIC_NOT_CREATABLE = new Set<string>([\n')
        for _, table in sorted(not_creatable):
            f.write(f'\t"{table}",\n')
        f.write(']);\n')
        f.write('\n/** Columns that become final once the row leaves these statuses; the server refuses them after that. */\n')
        f.write('export const GENERIC_STATUS_LOCKS: Record<\n\tstring,\n\t{ columns: readonly string[]; statuses: readonly string[]; message: string }\n> = {\n')
        for table, names, statuses, message in sorted(status_locks):
            cols = ', '.join(f'"{c}"' for c in re.findall(r'"([a-z0-9_]+)"', names))
            kept = ', '.join(f'"{v}"' for v in re.findall(r"'([A-Z_]+)'", statuses))
            f.write(f'\t{table}: {{\n\t\tcolumns: [{cols}],\n\t\tstatuses: [{kept}],\n\t\tmessage: "{message}",\n\t}},\n')
        f.write('};\n')
        f.write('\n/** Statuses in which a row may be deleted, and what to say otherwise. */\n')
        f.write('export const GENERIC_DELETE_LOCKS: Record<\n\tstring,\n\t{ statuses: readonly string[]; message: string }\n> = {\n')
        for table, statuses, message in sorted(delete_locks):
            kept = ', '.join(f'"{v}"' for v in re.findall(r"'([A-Z_]+)'", statuses))
            f.write(f'\t{table}: {{ statuses: [{kept}], message: "{message}" }},\n')
        f.write('};\n')
        f.write('\n/** Records whose status is changed with `POST /rows/{module}/{table}/{id}/status`: from each status to the next ones. */\n')
        f.write('export const STATUS_STEPS: Record<\n\tstring,\n\t{\n\t\tmodule: string;\n\t\tpermissions: readonly string[];\n\t\tsteps: Record<string, readonly string[]>;\n\t}\n> = {\n')
        for table, module, permissions, steps in sorted(status_steps):
            names = ', '.join(f'"{one}"' for one in permissions)
            f.write(f'\t{table}: {{\n\t\tmodule: "{module}",\n\t\tpermissions: [{names}],\n\t\tsteps: {{\n')
            for first, rest in steps:
                f.write(f'\t\t\t{first}: [' + ', '.join(f'"{one}"' for one in rest) + '],\n')
            f.write('\t\t},\n\t},\n')
        f.write('};\n')
        f.write('\n/** Who besides the admin reads and writes a generic path table; `office` leaves out teachers. */\n')
        f.write('export const GENERIC_GRANTS: Record<\n\tstring,\n\t{ read: readonly string[]; write: readonly string[]; office: boolean }\n> = {\n')
        for table, (may_read, may_write, office) in sorted(row_grants.items()):
            quoted = lambda names: ', '.join(f'"{one}"' for one in names)
            f.write(f'\t{table}: {{ read: [{quoted(may_read)}], write: [{quoted(may_write)}], office: {str(office).lower()} }},\n')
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
