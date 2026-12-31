import re, glob, os, json, collections, sys

from pathlib import Path
REPO = Path(__file__).resolve().parents[2]
OUT_DIR = REPO / "tools" / "analysis" / "out"
OUT_DIR.mkdir(parents=True, exist_ok=True)
ROOT = str(REPO / "backend")
os.chdir(ROOT)
main = open("bins/edutren-server/src/main.rs", encoding="utf-8").read()
pref = {}
for m in re.finditer(r'"(/[a-z_/]+)",\s*(?:module_route\(\s*state,\s*ModuleCode::([A-Za-z]+),\s*)?(mod_[a-z_]+)::([a-z_]+)\(\)', main):
    pref[(m.group(3), m.group(4))] = (m.group(1), m.group(2) or "Academic")
# ModuleCode for non-module_route nests (explicit guard closure)
for m in re.finditer(r'"(/[a-z_/]+)",\s*(mod_[a-z_]+)::([a-z_]+)\(\)\.layer.*?ModuleCode::([A-Za-z]+)', main, re.S):
    pref[(m.group(2), m.group(3))] = (m.group(1), m.group(4))
# `module_guard` audits every successful write request, so module routes
# mounted through that guard are audited in the gateway. Checked from its source so
# removing the `audit_write` call directly lowers the inventory count.
_mw = open("crates/edutren-core/src/middleware.rs", encoding="utf-8").read()
_guard = _mw[_mw.find("pub async fn module_guard"):]
_guard = _guard[: _guard.find(chr(10) + "}" + chr(10)) + 3]
GATEWAY_AUDIT = "write_audit::audit_write" in _guard
# POSTs that only read (file uploads for hashing, without write SQL).
# Reviewed by hand; only add one when the handler is proven not to mutate data.
READ_ONLY_POST = {
    ("mod_sign", "public_check_file"),
    # The kiosk screen sends its pairing code and the card in the body; only a press writes.
    ("mod_services", "open_session"),
    ("mod_services", "scan"),
}
PUBLIC = {("mod_repository", "public_router"): "/public/repository", ("mod_website", "public_router"): "/public", ("mod_sign", "public_router"): "/public/sign", ("mod_federation", "public_router"): "/public", ("mod_invoicing", "public_router"): "/public", ("mod_services", "public_router"): "/public"}

def crate_function_bodies(f):
    """Peta nama fungsi -> badan fungsi untuk seluruh berkas crate.

    Router modul sering berada di `src/lib.rs` sementara handler-nya di berkas lain
    (mis. `hr_admin.rs`). Tanpa peta lintas berkas, inventory melihat badan kosong dan
    melaporkan guard/audit hilang padahal ada. Nama ganda dimenangkan oleh `lib.rs`.
    """
    crate_dir = os.path.dirname(f)
    files = [f] + sorted(
        p for p in glob.glob(os.path.join(crate_dir, "**", "*.rs"), recursive=True)
        if os.path.abspath(p) != os.path.abspath(f)
    )
    bodies = {}
    for path in files:
        text = open(path, encoding="utf-8").read().split("#[cfg(test)]")[0]
        fns = {m.group(1): m.start() for m in re.finditer(r"\n(?:pub(?:\([a-z]+\))? )?(?:async )?fn ([a-z_0-9]+)\s*\(", text)}
        order = sorted((pos, name) for name, pos in fns.items())
        for i, (pos, name) in enumerate(order):
            end = order[i + 1][0] if i + 1 < len(order) else len(text)
            bodies.setdefault(name, text[pos:end])
    return bodies


def scan_file(f, crate, prefix_fn, crate_bodies=None):
    """Baris inventaris satu berkas router. `prefix_fn(router_name)` -> prefix atau None."""
    text = open(f, encoding="utf-8").read().split("#[cfg(test)]")[0]
    fns = {m.group(1): m.start() for m in re.finditer(r"\n(?:pub(?:\([a-z]+\))? )?(?:async )?fn ([a-z_0-9]+)\s*\(", text)}
    order = sorted((pos, name) for name, pos in fns.items())

    def body(name):
        i = [name for _, name in order].index(name)
        e = order[i + 1][0] if i + 1 < len(order) else len(text)
        return text[fns[name]:e]

    out = []
    # `Router<AppState>` may be written with a full path (`axum::Router<AppState>`).
    for rm in re.finditer(r"pub fn ([a-z_]+)\(\) -> (?:\w+::)*Router<AppState> \{(.*?)\n\}", text, re.S):
        rname, rb = rm.group(1), rm.group(2)
        # Routers from other files that are `merge`d (e.g. `.merge(ppdb::router())`) are served
        # under the same prefix, so their routes' guard/audit are checked too.
        for mod_name, fn_name in re.findall(r"\.merge\(\s*([a-z_]+)::([a-z_]+)\(\)\s*\)", rb):
            src_dir = os.path.dirname(f)
            other = os.path.join(src_dir, f"{mod_name}.rs")
            if not os.path.exists(other):
                other = os.path.join(src_dir, mod_name, "mod.rs")
            if not os.path.exists(other):
                continue
            other_text = open(other, encoding="utf-8").read().split("#[cfg(test)]")[0]
            mm = re.search(rf"pub fn {fn_name}\(\) -> (?:\w+::)*Router<AppState> \{{(.*?)\n\}}", other_text, re.S)
            if mm:
                rb += mm.group(1)
        prefix = prefix_fn(rname)
        # Methods may be written with a full path (`axum::routing::patch(handler)`);
        # without this such routes would not enter the inventory and would pass the guard/audit gate.
        for r in re.finditer(r'\.route\(\s*"([^"]+)",\s*((?:(?:axum::routing::)?[a-z]+\([a-z_:]+\)\s*\.?\s*)+),?\s*\)', rb, re.S):
            for mm in re.finditer(r"(get|post|put|patch|delete)\(([a-z_:]+)\)", r.group(2)):
                meth, h = mm.group(1).upper(), mm.group(2).split("::")[-1]
                b = crate_bodies.get(h, "") if crate_bodies is not None else (body(h) if h in fns else "")
                callees = [c for c in set(re.findall(r"\b([a-z_0-9]+)\(", b))
                            if (crate_bodies is not None and c in crate_bodies) or c in fns]
                if crate_bodies is not None:
                    bb = b + "".join(crate_bodies[c] for c in callees if c != h)
                else:
                    bb = b + "".join(body(c) for c in callees)
                if re.search(r"require_roles|require_superadmin|require_permission|require_any_permission|require_read_permission", bb):
                    role = "ROLE"
                elif "role_matches_step" in bb:
                    role = "STEP"
                elif re.search(r"portal_self::(?:staff_)?actor\(|own_student_filter|portal_self::rows", bb):
                    # Guard portal lintas crate: `PortalSelf` + saringan identitas pelaku.
                    role = "PORTAL"
                else:
                    role = "-"
                out.append(dict(
                    crate=crate, prefix=prefix, path=r.group(1), method=meth, handler=h, role=role,
                    auth="AuthContext" in b[:800],
                    scope=bool(re.search(r"active_module_scope|scope_id", bb)),
                    writes=((meth != "GET" and (crate, h) not in READ_ONLY_POST)
                            or bool(re.search(r"(?i)INSERT INTO|UPDATE\s+[a-z_]+\s+SET|DELETE FROM", b))),
                    audit="AuditRecorder" in bb or (GATEWAY_AUDIT and prefix != "?"),
                    audit_source=("handler" if "AuditRecorder" in bb else
                                  "gateway" if (GATEWAY_AUDIT and prefix != "?") else "-"),
                    idem=False,
                ))
    return out


rows = []
for f in sorted(glob.glob("crates/modules/*/src/lib.rs")):
    crate = os.path.basename(os.path.dirname(os.path.dirname(f))).replace("-", "_")

    def mod_prefix(rname, _crate=crate):
        p = pref.get((_crate, rname))
        return p[0] if p else PUBLIC.get((_crate, rname), "?")

    rows.extend(scan_file(f, crate, mod_prefix, crate_function_bodies(f)))

# Core: the `/api/v1/rows` route mounts POST/PATCH/DELETE guarded by `Manage` and audits
# itself through `AuditRecorder`. Scanning core files is not used because the `nest`
# prefix resolution (e.g. `/roles` + `/custom`) is not precise here yet; `check_endpoint_guards.py`
# with a baseline closes that gap per endpoint.

json.dump(rows, open(OUT_DIR / "endpoints.json", "w"))
w = [r for r in rows if r["writes"]]
print("endpoint-method pairs:", len(rows), "| authenticated:", sum(r["auth"] for r in rows), "| write:", len(w),
      "| write+role guard:", sum(r["role"] != "-" for r in w), "| write w/o scope:", sum(not r["scope"] for r in w),
      "| write w/ audit:", sum(r["audit"] for r in w))
by = collections.defaultdict(lambda: [0, 0, 0, 0])
for r in rows:
    k = r["prefix"]
    by[k][0] += 1
    if r["writes"]:
        by[k][1] += 1
        if r["role"] != "-":
            by[k][2] += 1
        if r["audit"]:
            by[k][3] += 1
for k, v in sorted(by.items()):
    print(f"{k:22s} total={v[0]:3d} writes={v[1]:3d} role_guarded={v[2]:3d} audited={v[3]:3d}")
print("unscoped authenticated endpoints:", [(r["prefix"] + r["path"], r["method"]) for r in rows if r["auth"] and not r["scope"]])
