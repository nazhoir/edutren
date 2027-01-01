#!/usr/bin/env python3
"""Ekstrak fakta per modul dari kode untuk spesifikasi `docs/modules/`.

Sumber (kode adalah sumber kebenaran, AGENTS.md §4):
  - backend/crates/edutren-shared/src/modules.rs   kode, nama, ringkasan, kategori, tier, prasyarat
  - backend/crates/edutren-shared/src/roles.rs     peran per modul
  - backend/bins/edutren-server/src/main.rs        prefix API, audiens, idempotency per router
  - backend/crates/modules/*/src/lib.rs            rute, handler, guard, DTO, kode galat, tabel
  - backend/migrations/*.sql                       tabel, kolom, enum CHECK, FK, UNIQUE
  - frontend/apps/web/src/routes/modules/[code]    konfigurasi UI generik (form, kolom, aksi)
  - frontend/apps/web/src/routes/**                halaman lain yang memanggil prefix modul

Keluaran: tools/analysis/out/module_facts.json

Pemakaian:
  python tools/analysis/module_facts.py
"""
from __future__ import annotations

import json
import re
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
BACKEND = REPO / "backend"
MODULES_DIR = BACKEND / "crates" / "modules"
MIGRATIONS = BACKEND / "migrations"
WEB = REPO / "frontend" / "apps" / "web" / "src"
OUT = HERE / "out" / "module_facts.json"

sys.path.insert(0, str(HERE))
from fkscan import owner as table_owner  # noqa: E402

# fkscan table owner version → official module code (ModuleCode::as_str).
OWNER_TO_CODE = {
    "higher_ed": "academic",
    "pddikti": "pddikti_connector",
    "lppm": "lppm_activities",
}


def code_of_owner(owner: str) -> str:
    return OWNER_TO_CODE.get(owner, owner)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


# ---------------------------------------------------------------- modules.rs
def parse_modules():
    src = read(BACKEND / "crates" / "edutren-shared" / "src" / "modules.rs")

    def fn_body(name: str) -> str:
        start = src.index(f"pub const fn {name}(")
        end = src.index("\n    }\n", start)
        return src[start:end]

    variant_code = dict(re.findall(r'Self::(\w+) => "([a-z_]+)"', fn_body("as_str")))
    deps = {}
    for variant, inner in re.findall(r"Self::(\w+) => &\[(.*?)\]", fn_body("depends_on"), re.S):
        deps[variant] = re.findall(r"Self::(\w+)", inner)
    tier_body = fn_body("tier")
    core_block = tier_body[: tier_body.index("ModuleTier::Core")]
    core = set(re.findall(r"Self::(\w+)", core_block))
    manifest = {}
    for variant, name, summary, category in re.findall(
        r'Self::(\w+) => \(\s*"([^"]+)",\s*"([^"]+)",\s*ModuleCategory::(\w+),\s*\)',
        fn_body("manifest"),
        re.S,
    ):
        manifest[variant] = (name, summary, category)
    rank_body = src[src.index("impl ModuleCategory"):]
    category_rank = {k: int(v) for k, v in re.findall(r"Self::(\w+) => (\d+),", rank_body[: rank_body.index("\n}\n")])}

    modules = {}
    for variant, code in variant_code.items():
        name, summary, category = manifest[variant]
        modules[code] = {
            "code": code,
            "variant": variant,
            "name": name,
            "summary": summary,
            "category": category,
            "category_rank": category_rank.get(category, 99),
            "tier": "core" if variant in core else "plugin",
            "depends_on": [variant_code[d] for d in deps.get(variant, [])],
        }
    return modules, variant_code


def parse_roles(variant_code):
    src = read(BACKEND / "crates" / "edutren-shared" / "src" / "roles.rs")
    roles = defaultdict(list)
    for code, label, module in re.findall(
        r'RoleSpec\s*\{\s*code:\s*"([A-Z_]+)",\s*label:\s*"([^"]+)",\s*module:\s*(None|Some\(ModuleCode::\w+\)),?\s*\}',
        src,
        re.S,
    ):
        m = re.search(r"ModuleCode::(\w+)", module)
        key = variant_code[m.group(1)] if m else "_core"
        roles[key].append({"code": code, "label": label})
    return dict(roles)


# ---------------------------------------------------------------- main.rs
def parse_mounts(variant_code):
    """(crate_ident, router_fn) -> {prefix, module, audience, idempotency}."""
    main = read(BACKEND / "bins" / "edutren-server" / "src" / "main.rs")
    mounts = {}
    # nest blok eksplisit: "/prefix", mod_x::router_fn().layer(... ModuleCode::V ...)
    for m in re.finditer(r'\.nest\(\s*"(/[a-z_/]+)",\s*(mod_[a-z_]+)::([a-z_]+)\(\)(.*?)\n    \)', main, re.S):
        prefix, crate, fn, block = m.groups()
        mod = re.search(r"ModuleCode::(\w+)", block)
        mounts[(crate, fn)] = {
            "prefix": prefix,
            "module": variant_code.get(mod.group(1)) if mod else None,
            "audience": "portal" if "RouteAudience::Portal" in block else "staff",
            "idempotency": "idempotency_guard" in block,
        }
    # module_route(state, ModuleCode::V, mod_x::fn())
    for m in re.finditer(
        r'"(/[a-z_/]+)",\s*module_route\(\s*state,\s*ModuleCode::(\w+),\s*(mod_[a-z_]+)::([a-z_]+)\(\)',
        main,
    ):
        prefix, variant, crate, fn = m.groups()
        mounts[(crate, fn)] = {
            "prefix": prefix,
            "module": variant_code[variant],
            "audience": "staff",
            "idempotency": False,
        }
    # Public routers are `merge`d into `/public` (main.rs). Public routers that exist in a crate
    # but are not merged are recorded as "unmounted" so the specification shows the gap.
    merged = set(re.findall(r"\.merge\((mod_[a-z_]+)::public_router\(\)\)", main))
    public = {
        "mod_repository": ("repository", "/public/repository"),
        "mod_website": ("website", "/public"),
        "mod_sign": ("sign", "/public/sign"),
        "mod_federation": ("federation", "/public/federation"),
        "mod_invoicing": ("invoicing", "/public/payments/webhook"),
    }
    for crate, (module, intended) in public.items():
        mounts.setdefault((crate, "public_router"), {
            "prefix": "/public" if crate in merged else intended,
            "module": module,
            "audience": "public" if crate in merged else "unmounted",
            "idempotency": False,
        })
    return mounts


# ---------------------------------------------------------------- facets.rs
def parse_facets(variant_code):
    """Modul faset (`edutren-shared/src/facets.rs`): fitur induk yang dijadikan
    modul sendiri. Kembalikan {kode faset: {host, routes: [(prefix, segmen)], tables}}."""
    src = read(BACKEND / "crates" / "edutren-shared" / "src" / "facets.rs")
    body = src[src.index("pub const FACETS"): src.index("\n];", src.index("pub const FACETS"))]
    out = {}
    for block in body.split("Facet {")[1:]:
        code = re.search(r"code:\s*ModuleCode::(\w+)", block).group(1)
        host = re.search(r"host:\s*ModuleCode::(\w+)", block).group(1)
        routes_part = block[block.index("routes:"): block.index("tables:")]
        tables_part = block[block.index("tables:"):]
        out[variant_code[code]] = {
            "host": variant_code[host],
            "routes": re.findall(r'\("([a-z_]+)",\s*"([a-z\-]+)"\)', routes_part),
            "tables": re.findall(r'"([a-z_0-9]+)"', tables_part),
        }
    return out


def facet_of_route(route, facets):
    """Faset pemilik rute induk (sama dengan `facet_for_path` di Rust)."""
    rest = route["path"].lstrip("/")
    if rest.startswith("portal/"):
        rest = rest[len("portal/"):]
    parts = [p for p in rest.split("/") if p]
    if not parts:
        return None
    prefix, tail = parts[0], parts[1:]
    for code, facet in facets.items():
        if facet["host"] != route["module"]:
            continue
        if any(p == prefix and seg in tail for p, seg in facet["routes"]):
            return code
    return None


# ---------------------------------------------------------------- Rust crate
STRUCT_RE = re.compile(r"(?:#\[derive\(([^)]*)\)\]\s*)?(?:#\[[^\]]*\]\s*)*pub struct (\w+)\s*\{(.*?)\n\}", re.S)
FIELD_RE = re.compile(r"((?:\s*///[^\n]*\n|\s*#\[[^\]]*\]\n)*)\s*pub (\w+):\s*([^,\n]+),")


def parse_structs(src: str):
    structs = {}
    for derive, name, body in STRUCT_RE.findall(src):
        fields = []
        for attrs, fname, ftype in FIELD_RE.findall(body):
            doc = " ".join(d.strip()[3:].strip() for d in attrs.splitlines() if d.strip().startswith("///"))
            optional = bool(ftype.strip().startswith("Option<") or re.search(r"serde\([^]]*\bdefault\b", attrs))
            fields.append({"name": fname, "type": ftype.strip(), "optional": optional, "doc": doc})
        structs[name] = {"derive": derive, "fields": fields}
    return structs


SHARED_STRUCTS = parse_structs(read(BACKEND / "crates" / "edutren-shared" / "src" / "response.rs"))


def split_fns(src: str):
    """{nama_fn: (signature_params, return_type, body)} untuk fn tingkat atas."""
    code = src.split("#[cfg(test)]")[0]
    fns = {}
    for m in re.finditer(r"\n(?:pub(?:\([a-z]+\))? )?(?:async )?fn (\w+)(?:<[^>]*>)?\s*\((.*?)\)\s*(?:->\s*(.*?))?\s*(?:where[^{]*)?\{\n", code, re.S):
        start = m.end()
        end = code.find("\n}\n", start)
        fns[m.group(1)] = (m.group(2), (m.group(3) or "").strip(), code[start:end if end != -1 else len(code)])
    return fns


def callees(fns, name, depth=2):
    """Fungsi yang dipanggil (BFS). Urutan deterministik agar Lampiran A stabil.

    Sebelumnya hasilnya berasal dari `set`, sehingga urutan badan fungsi yang
    digabung berubah antar proses dan urutan kode galat di Lampiran A ikut berubah.
    """
    seen, order, frontier = {name}, [], [name]
    for _ in range(depth):
        nxt = []
        for f in frontier:
            body = fns.get(f, ("", "", ""))[2]
            for c in sorted(set(re.findall(r"\b([a-z_0-9]+)\(", body))):
                if c in fns and c not in seen:
                    seen.add(c)
                    order.append(c)
                    nxt.append(c)
        frontier = nxt
    return order


CODE_RE = re.compile(r"[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+")
RULE_RE = re.compile(r"(?:FR|BR|NFR|TC)-[A-Z0-9\-]+")
# Single-line string literals (multi-line raw SQL strings are not read).
STR_TOKEN = re.compile(r'"((?:[^"\
]|\.)*)"')
ERR_PREFIX = re.compile(r"(AppError::\w+|invalid\w*|\w*_error|reject\w*|fail\w*)\(\s*(?:\"[a-z_]+\",\s*)?$")


def error_codes(text: str):
    """Kode galat + aturan + pesan dari pemanggilan `AppError::*`/helper `invalid(...)`.

    Pesan diambil dari literal string berikutnya dalam panggilan yang sama (maks 200
    karakter setelah kode); bila pesan berupa variabel, pesan dibiarkan kosong.
    """
    tokens = [(m.start(), m.end(), m.group(1)) for m in STR_TOKEN.finditer(text)]
    out, seen = [], set()
    for i, (start, end, value) in enumerate(tokens):
        if not CODE_RE.fullmatch(value) or value in seen:
            continue
        if not ERR_PREFIX.search(text[max(0, start - 120): start]):
            continue
        rule = message = None
        for start2, _end2, value2 in tokens[i + 1: i + 4]:
            if start2 - end > 200 or CODE_RE.fullmatch(value2):
                break
            if rule is None and RULE_RE.fullmatch(value2):
                rule = value2
                continue
            if " " in value2 and re.search(r"[a-z]", value2):
                message = value2.replace('\\"', '"')
                break
        seen.add(value)
        out.append({"code": value, "rule": rule, "message": message})
    return out


def guard_of(text: str):
    perms = sorted(set(re.findall(r"Permission::(\w+)", text)))
    out = {"permissions": perms}
    if "require_any_permission" in text:
        out["mode"] = "any"
    roles = re.findall(r"require_roles\(\s*&?auth,\s*(\w+|&\[[^\]]*\])", text)
    if roles:
        out["roles"] = sorted(set(roles))
    if "role_matches_step" in text:
        out["step_role"] = True
    if "require_superadmin" in text:
        out["superadmin"] = True
    ident = [k for k in ("current_student", "current_person", "current_employee", "owns_employee",
                         "guardian_of", "require_self_student", "require_student_context") if k in text]
    if ident:
        out["identity"] = ident
    return out


SQL_TABLE = re.compile(r"\b(INSERT INTO|UPDATE|DELETE FROM|FROM|JOIN)\s+(?:m_[a-z0-9_]+\.)?([a-z_][a-z0-9_]*)", re.I)


def sql_of(text: str):
    writes, reads = set(), set()
    for verb, table in SQL_TABLE.findall(text):
        t = table.lower()
        if not re.match(r"^(mod|core|edu|grd|rpt|cur|lms|cbt|bk|saf|ind|lib|pt|pddikti|repo|jrn|qa|lppm|cms"
                        r"|alm|ins|csl|zis|kop|shp|gst|ksk|trn|fo|obe|oapi|dpd|wa|ai|gws)_", t):
            continue
        (writes if verb.upper() != "FROM" and verb.upper() != "JOIN" else reads).add(t)
    return sorted(writes), sorted(reads - writes)


def extractor_types(params: str):
    out = {}
    for kind in ("Json", "Query", "Path", "Multipart", "Bytes"):
        m = re.search(rf"(?:axum::extract::)?{kind}\([^)]*\)\s*:\s*(?:axum::extract::)?{kind}<(.+?)>\s*(?:,|$)", params, re.S)
        if m:
            out[kind.lower()] = m.group(1).strip()
        elif re.search(rf"\b{kind}\b", params) and kind in ("Multipart", "Bytes"):
            out[kind.lower()] = kind
    return out


def response_type(ret: str):
    m = re.search(r"PaginatedResponse<\s*(\w+)\s*>", ret)
    if m:
        return {"shape": "page", "type": m.group(1)}
    m = re.search(r"ApiResponse<\s*Vec<\s*(\w+)\s*>\s*>", ret)
    if m:
        return {"shape": "list", "type": m.group(1)}
    m = re.search(r"ApiResponse<\s*Option<\s*(\w+)\s*>\s*>", ret)
    if m:
        return {"shape": "optional", "type": m.group(1)}
    m = re.search(r"ApiResponse<\s*([\w:]+)\s*>", ret)
    if m:
        return {"shape": "one", "type": m.group(1).split("::")[-1]}
    if "Response" in ret or "IntoResponse" in ret:
        return {"shape": "raw", "type": "Response"}
    return {"shape": "?", "type": ret[:60]}


ROUTE_RE = re.compile(r'\.route\(\s*"([^"]+)",\s*((?:(?:[a-z_]+::)*[a-z]+\([a-z_:]+\)\s*\.?\s*)+),?\s*\)', re.S)


def crate_source_files(crate_dir: Path):
    """`lib.rs` lebih dulu, lalu berkas .rs lain di crate."""
    primary = crate_dir / "src" / "lib.rs"
    others = sorted(
        p for p in (crate_dir / "src").rglob("*.rs") if p != primary
    )
    return primary, others


def crate_functions(crate_dir: Path):
    """Peta fungsi lintas berkas; handler boleh tinggal di modul lain."""
    primary, others = crate_source_files(crate_dir)
    fns = split_fns(read(primary))
    for path in others:
        for name, value in split_fns(read(path)).items():
            fns.setdefault(name, value)
    return fns


def crate_structs(crate_dir: Path):
    primary, others = crate_source_files(crate_dir)
    structs = parse_structs(read(primary))
    for path in others:
        for name, value in parse_structs(read(path)).items():
            structs.setdefault(name, value)
    return structs


def merged_router_bodies(crate_dir: Path, body: str) -> str:
    """Isi router berkas lain yang di-`merge` ke router `lib.rs` (`.merge(ppdb::router())`).

    Tanpa ini rute seperti PPDB (`mod-students/src/ppdb.rs`) tidak tercatat di
    spesifikasi dan manifest walaupun dilayani di bawah prefix yang sama.
    """
    out = []
    for module, fn in re.findall(r"\.merge\(\s*([a-z_]+)::([a-z_]+)\(\)\s*\)", body):
        path = crate_dir / "src" / f"{module}.rs"
        if not path.exists():
            path = crate_dir / "src" / module / "mod.rs"
        if not path.exists():
            continue
        text = read(path)
        m = re.search(rf"pub fn {fn}\(\) -> (?:\w+::)*Router<AppState> \{{(.*?)\n\}}", text, re.S)
        if m:
            out.append(m.group(1))
    return "".join(out)


def parse_crate(crate_dir: Path, mounts):
    src = read(crate_dir / "src" / "lib.rs")
    fns = crate_functions(crate_dir)
    structs = crate_structs(crate_dir)
    crate_ident = crate_dir.name.replace("-", "_")
    routes = []
    for rm in re.finditer(r"pub fn ([a-z_]+)\(\) -> Router<AppState> \{(.*?)\n\}", src, re.S):
        router_fn, body = rm.groups()
        mount = mounts.get((crate_ident, router_fn))
        if not mount:
            continue
        body = body + merged_router_bodies(crate_dir, body)
        for r in ROUTE_RE.finditer(body):
            path = r.group(1)
            for mm in re.finditer(r"(get|post|put|patch|delete)\(([a-z_:]+)\)", r.group(2)):
                method, handler = mm.group(1).upper(), mm.group(2).split("::")[-1]
                params, ret, hbody = fns.get(handler, ("", "", ""))
                text = hbody + "".join(fns[c][2] for c in callees(fns, handler) if c in fns)
                full = (mount["prefix"].rstrip("/") + ("" if path == "/" else path)) or "/"
                writes, reads = sql_of(text)
                ext = extractor_types(params)
                req_type = ext.get("json") or ext.get("query")
                req_type = req_type.split("::")[-1] if req_type else None
                routes.append({
                    "method": method,
                    "path": full,
                    "router": router_fn,
                    "handler": handler,
                    "module": mount["module"],
                    "audience": mount["audience"],
                    "idempotency": mount["idempotency"] and method == "POST" and (
                        full.rstrip("/").rsplit("/", 1)[-1] in {"pay", "topup", "debit", "auto-debit", "save", "withdraw", "internal-transfer"}
                        or full.rstrip("/").endswith(("/expenses", "/attendance", "/pos"))
                    ),
                    "guard": guard_of(text),
                    "extractors": ext,
                    "request": req_type,
                    "request_fields": (structs.get(req_type) or SHARED_STRUCTS.get(req_type) or {}).get("fields") if req_type else None,
                    "response": response_type(ret),
                    "audit": "AuditRecorder" in text,
                    "audit_actions": sorted(set(re.findall(r'action:\s*"([A-Z_]+)"', text))),
                    "tables_write": writes,
                    "tables_read": reads,
                    "errors": error_codes(text),
                })
    for r in routes:
        rt = r["response"]["type"]
        r["response_fields"] = (structs.get(rt) or SHARED_STRUCTS.get(rt) or {}).get("fields")
    return routes, structs


# ---------------------------------------------------------------- migrations
TYPE_PAT = r"[A-Z][A-Z0-9_]*(?:\s+(?:PRECISION|VARYING|WITH TIME ZONE|WITHOUT TIME ZONE))?(?:\s*\([0-9, ]+\))?(?:\[\])?"
COL_RE = re.compile(rf"^\s*([a-z_][a-z0-9_]*)\s+({TYPE_PAT})(.*)$")


# Single-value CHECK: `CHECK (col IN (...))` or the conditional form
# `CHECK (col IS NULL OR col IN (...))` (used for nullable columns since 20261210000032).
ENUM_CHECK_RE = re.compile(r"CHECK\s*\(\s*(?:\w+\s+IS\s+NULL\s+OR\s+)?\w+\s+IN\s*\(([^)]*)\)", re.S)
ENUM_CHECK_MULTI_RE = re.compile(
    r"CHECK\s*\(\s*(?:([a-z_]+)\s+IS\s+NULL\s+OR\s+)?([a-z_]+)\s+IN\s*\((.*?)\)\s*\)", re.S
)


def enum_values(match):
    return re.findall(r"'([^']+)'", match.group(1)) if match else None


def parse_migrations():
    tables = {}
    order = []
    for f in sorted(MIGRATIONS.glob("*.sql")):
        s = read(f)
        for m in re.finditer(r"((?:--[^\n]*\n)*)CREATE TABLE(?: IF NOT EXISTS)? (?:[a-z_0-9]+\.)?([a-z_0-9]+)\s*\((.*?)\n\)(?:\s*PARTITION[^;]*)?;", s, re.S):
            comment, name, body = m.groups()
            cols, uniques, checks = {}, [], []
            depth_lines = body.split("\n")
            for line in depth_lines:
                stripped = line.strip().rstrip(",")
                if not stripped or stripped.startswith("--"):
                    continue
                up = stripped.upper()
                # A table-level constraint line, not a column with a similar name (e.g. `check_in`).
                constraint = re.match(r"(UNIQUE|PRIMARY KEY|CHECK|CONSTRAINT|EXCLUDE|FOREIGN KEY)\s*[\s(]", up)
                if constraint:
                    if constraint.group(1) == "UNIQUE":
                        uniques.append(stripped)
                    elif constraint.group(1) in ("CHECK", "CONSTRAINT"):
                        checks.append(stripped)
                    continue
                cm = COL_RE.match(line)
                if not cm:
                    continue
                cname, ctype, rest = cm.groups()
                if cname in {"unique", "primary", "check", "constraint"}:
                    continue
                ref = re.search(r"REFERENCES\s+(?:[a-z_0-9]+\.)?([a-z_0-9]+)", rest)
                enum = ENUM_CHECK_RE.search(rest)
                default = re.search(r"DEFAULT\s+('[^']*'|[A-Za-z0-9_.()']+)", rest)
                cols[cname] = {
                    "type": ctype.strip(),
                    "not_null": "NOT NULL" in rest.upper() or "PRIMARY KEY" in rest.upper(),
                    "default": default.group(1) if default else None,
                    "references": ref.group(1) if ref else None,
                    "enum": enum_values(enum),
                    "unique": "UNIQUE" in rest.upper(),
                }
            # Multi-line CHECK: status VARCHAR(...) ... CHECK (status IN (...)) can be on separate lines
            for cm in ENUM_CHECK_MULTI_RE.finditer(body):
                _nullable, col, vals = cm.groups()
                if col in cols:
                    cols[col]["enum"] = re.findall(r"'([^']+)'", vals)
            desc = " ".join(line.lstrip("-").strip() for line in comment.strip().splitlines()) if comment.strip() else ""
            tables[name] = {
                "name": name,
                "owner": code_of_owner(table_owner(name)),
                "columns": cols,
                "unique": uniques,
                "checks": checks,
                "description": desc,
                "migration": f.name,
                "rls": False,
            }
            order.append(name)
        for m in re.finditer(r"ALTER TABLE (?:[a-z_0-9]+\.)?([a-z_0-9]+)(.*?);", s, re.S):
            name, rest = m.groups()
            t = tables.get(name)
            if not t:
                continue
            for am in re.finditer(rf"ADD COLUMN(?: IF NOT EXISTS)? ([a-z_0-9]+) ({TYPE_PAT})([^,]*)", rest):
                cname, ctype, crest = am.groups()
                ref = re.search(r"REFERENCES\s+(?:[a-z_0-9]+\.)?([a-z_0-9]+)", crest)
                enum = ENUM_CHECK_RE.search(crest)
                default = re.search(r"DEFAULT\s+('[^']*'|[A-Za-z0-9_.()']+)", crest)
                t["columns"][cname] = {
                    "type": ctype.strip(),
                    "not_null": "NOT NULL" in crest.upper(),
                    "default": default.group(1) if default else None,
                    "references": ref.group(1) if ref else None,
                    "enum": enum_values(enum),
                    "unique": "UNIQUE" in crest.upper(),
                    "added_in": f.name,
                }
            for cm in re.finditer(
                r"ADD CONSTRAINT \w+\s+CHECK\s*\(\s*(?:([a-z_]+)\s+IS\s+NULL\s+OR\s+)?([a-z_]+)\s+IN\s*\((.*?)\)\s*\)",
                rest,
                re.S,
            ):
                _nullable, col, vals = cm.groups()
                if col in t["columns"]:
                    t["columns"][col]["enum"] = re.findall(r"'([^']+)'", vals)
            if "ENABLE ROW LEVEL SECURITY" in rest.upper():
                t["rls"] = True
        for m in re.finditer(r"FOREACH\s+table_name\s+IN\s+ARRAY\s+ARRAY\s*\[(.*?)\]", s, re.S | re.I):
            for tname in re.findall(r"'([a-z_0-9]+)'", m.group(1)):
                if tname in tables:
                    tables[tname]["rls"] = True
        # Tables dropped by a migration (e.g. `pst_violations` after its data moved to the
        # `discipline` module) are no longer module facts.
        for m in re.finditer(
            r"^\s*DROP TABLE(?: IF EXISTS)? (?:[a-z_0-9]+\.)?([a-z_0-9]+)", s, re.M | re.I
        ):
            if tables.pop(m.group(1), None) is not None:
                order.remove(m.group(1))
    return tables


# ---------------------------------------------------------------- frontend
UI_MODULES = WEB / "lib" / "modules"


def module_config_files():
    """Files under `lib/modules/` that declare module screens (`ModuleUi`), tests excluded."""
    for path in sorted(UI_MODULES.rglob("*.ts")):
        if path.name.endswith(".test.ts"):
            continue
        src = read(path)
        if "ModuleUi" in src and re.search(r'(?m)^\t+code: "[a-z_]+",', src):
            yield path, src


def parse_web_configs():
    """Layar generik `/modules/<kode>` dibaca dari registri UI modul.

    Halaman `routes/modules/[code]/+page.svelte` hanya memanggil `ModuleHome`; daftar
    layar (key, tabel, label) hidup di `lib/modules/<grup>/<kode>.ts` sebagai literal objek
    (dulu `lib/shared/modules/*.ts`, dipecah per modul pada K-100). Parser statis dipakai
    supaya CI tidak perlu Node/bun. Indentasi dihitung dari baris `code:` modul, jadi modul
    di dalam array maupun sebagai objek tunggal terbaca sama.
    """
    configs = {}
    view_key = re.compile(r'\bkey:\s*"([^"]+)"')
    for path, src in module_config_files():
        indents = [len(m.group(1)) for m in re.finditer(r'(?m)^(\t+)code: "[a-z_]+",', src)]
        base = min(indents)
        module_start = re.compile(rf'(?m)^\t{{{base}}}code: "([a-z_]+)",')
        starts = [(m.start(), m.group(1)) for m in module_start.finditer(src)]
        for index, (pos, code) in enumerate(starts):
            end = starts[index + 1][0] if index + 1 < len(starts) else len(src)
            block = src[pos:end]
            keys = [(m.start(), m.group(1)) for m in view_key.finditer(block)]
            views = []
            for k_index, (k_pos, key) in enumerate(keys):
                seg = block[k_pos: keys[k_index + 1][0] if k_index + 1 < len(keys) else len(block)]
                table = re.search(r'\btable:\s*"([^"]+)"', seg)
                label = re.search(r'\blabel:\s*"([^"]+)"', seg)
                read_perm = re.search(r'\bread:\s*(\[[^\]]*\]|"[^"]+")', seg)
                views.append({
                    "key": key,
                    "table": table.group(1) if table else None,
                    "label": label.group(1) if label else None,
                    # Only the screen's own `hidden` (two levels below the module);
                    # `hidden: true` on a column/form configuration does not hide the screen.
                    "hidden": bool(re.search(rf'(?m)^\t{{{base + 2}}}hidden:\s*true', seg)),
                    # The screen's read permission (any one is enough) for the manifest's `ui.web`.
                    "read": re.findall(r'"([A-Z_]+)"', read_perm.group(1)) if read_perm else [],
                })
            title = re.search(rf'(?m)^\t{{{base}}}label: "([^"]+)"', block)
            icon = re.search(rf'(?m)^\t{{{base}}}icon: "([^"]+)"', block)
            configs[code] = {
                "title": title.group(1) if title else code,
                "icon": icon.group(1) if icon else None,
                "views": views,
            }
    return configs


def ui_references(prefixes_by_module):
    """Halaman web selain halaman generik yang memanggil prefix API modul."""
    refs = defaultdict(list)
    generic = WEB / "routes" / "modules"
    files = [p for p in WEB.rglob("*.svelte") if not p.is_relative_to(generic)]
    for f in files:
        s = read(f)
        rel = f.relative_to(REPO).as_posix()
        for code, prefixes in prefixes_by_module.items():
            for prefix in prefixes:
                if prefix.startswith("/public"):
                    continue
                if re.search(rf"[\"'`]{re.escape(prefix)}(?:/|[\"'`?])", s):
                    refs[code].append(rel)
                    break
    return {k: sorted(set(v)) for k, v in refs.items()}


def main():
    modules, variant_code = parse_modules()
    roles = parse_roles(variant_code)
    mounts = parse_mounts(variant_code)
    tables = parse_migrations()
    web = parse_web_configs()

    facets = parse_facets(variant_code)
    crates_by_module = defaultdict(set)
    routes_by_module = defaultdict(list)
    for crate_dir in sorted(p for p in MODULES_DIR.iterdir() if (p / "src" / "lib.rs").exists()):
        routes, _ = parse_crate(crate_dir, mounts)
        for r in routes:
            # Routes of features split into their own modules are recorded under their facet.
            facet = facet_of_route(r, facets)
            if facet:
                r["facet_of"] = r["module"]
                r["module"] = facet
            routes_by_module[r["module"]].append(r)
            crates_by_module[r["module"]].add(crate_dir.name)

    prefixes = defaultdict(set)
    for (crate, fn), m in mounts.items():
        if m["module"]:
            prefixes[m["module"]].add(m["prefix"])
    for code, facet in facets.items():
        for prefix, _segment in facet["routes"]:
            prefixes[code].add(f"/{prefix}")
    refs = ui_references({k: sorted(v) for k, v in prefixes.items()})

    tables_by_module = defaultdict(list)
    for t in tables.values():
        tables_by_module[t["owner"]].append(t)

    result = {}
    for code, meta in sorted(modules.items(), key=lambda kv: (kv[1]["tier"] != "core", kv[1]["category_rank"], kv[1]["name"])):
        owned = sorted(tables_by_module.get(code, []), key=lambda t: t["name"])
        relations = []
        for t in owned:
            for col, c in t["columns"].items():
                if c["references"]:
                    target_owner = code_of_owner(table_owner(c["references"]))
                    relations.append({
                        "from": f"{t['name']}.{col}",
                        "to": c["references"],
                        "to_module": target_owner,
                        "cross_module": target_owner not in (code, "core"),
                    })
        incoming = []
        for other in tables.values():
            if other["owner"] == code:
                continue
            for col, c in other["columns"].items():
                if c["references"] and code_of_owner(table_owner(c["references"])) == code:
                    incoming.append({"from": f"{other['name']}.{col}", "from_module": other["owner"], "to": c["references"]})
        result[code] = {
            **meta,
            "crates": sorted(crates_by_module.get(code, [])),
            "prefixes": sorted(prefixes.get(code, [])),
            "roles": roles.get(code, []),
            "routes": routes_by_module.get(code, []),
            "tables": owned,
            "relations": relations,
            "incoming_relations": incoming,
            "web_config": web.get(code),
            "ui_references": refs.get(code, []),
            **({"facet": facets[code]} if code in facets else {}),
        }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps({"core_roles": roles.get("_core", []), "modules": result}, indent=1, ensure_ascii=False), encoding="utf-8")
    total_routes = sum(len(m["routes"]) for m in result.values())
    print(f"modul: {len(result)}; rute: {total_routes}; tabel: {sum(len(m['tables']) for m in result.values())}; "
          f"UI generik: {sum(1 for m in result.values() if m['web_config'])} -> {OUT.relative_to(REPO)}")


if __name__ == "__main__":
    main()
