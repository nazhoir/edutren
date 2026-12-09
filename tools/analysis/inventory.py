import re, glob, os, json, collections, sys

from pathlib import Path
REPO = Path(__file__).resolve().parents[2]
OUT_DIR = REPO / "tools" / "analysis" / "out"
OUT_DIR.mkdir(parents=True, exist_ok=True)
ROOT = str(REPO / "backend")
os.chdir(ROOT)
main = open("bins/postren-server/src/main.rs", encoding="utf-8").read()
pref = {}
for m in re.finditer(r'"(/[a-z_/]+)",\s*(?:module_route\(\s*state,\s*ModuleCode::([A-Za-z]+),\s*)?(mod_[a-z_]+)::([a-z_]+)\(\)', main):
    pref[(m.group(3), m.group(4))] = (m.group(1), m.group(2) or "Academic")
# ModuleCode for non-module_route nests (explicit guard closure)
for m in re.finditer(r'"(/[a-z_/]+)",\s*(mod_[a-z_]+)::([a-z_]+)\(\)\.layer.*?ModuleCode::([A-Za-z]+)', main, re.S):
    pref[(m.group(2), m.group(3))] = (m.group(1), m.group(4))
PUBLIC = {("mod_repository", "public_router"): "/public/repository", ("mod_website", "public_router"): "/public", ("mod_sign", "public_router"): "/public/sign"}

rows = []
for f in sorted(glob.glob("crates/modules/*/src/lib.rs")):
    crate = os.path.basename(os.path.dirname(os.path.dirname(f))).replace("-", "_")
    s = open(f, encoding="utf-8").read().split("#[cfg(test)]")[0]
    fns = {m.group(1): m.start() for m in re.finditer(r"\n(?:pub )?(?:async )?fn ([a-z_0-9]+)\s*\(", s)}
    order = sorted((p, n) for n, p in fns.items())

    def body(n):
        i = [x for x, _ in order].index(fns[n])
        e = order[i + 1][0] if i + 1 < len(order) else len(s)
        return s[fns[n]:e]

    for rm in re.finditer(r"pub fn ([a-z_]+)\(\) -> Router<AppState> \{(.*?)\n\}", s, re.S):
        rname, rb = rm.group(1), rm.group(2)
        p = pref.get((crate, rname))
        prefix = p[0] if p else PUBLIC.get((crate, rname), "?")
        for r in re.finditer(r'\.route\(\s*"([^"]+)",\s*((?:[a-z]+\([a-z_:]+\)\s*\.?\s*)+),?\s*\)', rb, re.S):
            for mm in re.finditer(r"(get|post|put|patch|delete)\(([a-z_:]+)\)", r.group(2)):
                meth, h = mm.group(1).upper(), mm.group(2).split("::")[-1]
                b = body(h) if h in fns else ""
                callees = [c for c in set(re.findall(r"\b([a-z_0-9]+)\(", b)) if c in fns and c != h]
                bb = b + "".join(body(c) for c in callees)
                if re.search(r"require_roles|require_superadmin|require_permission|require_any_permission", bb):
                    role = "ROLE"
                elif "role_matches_step" in bb:
                    role = "STEP"
                else:
                    role = "-"
                rows.append(dict(
                    crate=crate, prefix=prefix, path=r.group(1), method=meth, handler=h, role=role,
                    auth="AuthContext" in b[:800],
                    scope=bool(re.search(r"active_module_scope|scope_id", bb)),
                    writes=meth != "GET" or bool(re.search(r"(?i)INSERT INTO|UPDATE\s+[a-z_]+\s+SET|DELETE FROM", b)),
                    audit="AuditRecorder" in bb,
                    idem=False,
                ))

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
