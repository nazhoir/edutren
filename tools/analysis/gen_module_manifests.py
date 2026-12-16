#!/usr/bin/env python3
"""Bangkitkan `module.json` v1 tiap modul dari kode (T-215).

Sumber kebenaran: `module_facts.py` (kode Rust + migrasi + rujukan UI).
Keluaran: `backend/crates/modules/mod-<x>/<id>.module.json` — satu paket per
modul, di crate pemiliknya (skema v1: `docs/system-analysis/specs/`).

Dependensi `requires` memakai **target** dokumen 09 bagian 9 (koreksi yang
disetujui, lihat task file WP-3.1), bukan `ModuleCode::depends_on` saat ini;
penyimpangan dicetak sebagai laporan supaya dapat ditinjau. Perilaku runtime
belum berubah karena registri masih memakai konstanta sampai WP-3.2.

Pemakaian:
    python tools/analysis/gen_module_manifests.py            # tulis manifest
    python tools/analysis/gen_module_manifests.py --check    # gagal bila basi
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
CRATES = REPO / "backend" / "crates" / "modules"
FACTS = HERE / "out" / "module_facts.json"

sys.path.insert(0, str(HERE))
import module_facts  # noqa: E402

VERSION = "0.1.0"
MIN_CORE = ">=0.1.0"

#: (requires, recommends) — target dokumen 09 bagian 9. Nama modul platform
#: yang belum ada (`notifications`, `ai`, `scheduler`) sengaja dibuang.
TARGET_DEPS: dict[str, tuple[list[str], list[str]]] = {
    "invoicing": (["students"], ["wallet", "accounting"]),
    "accounting": ([], ["invoicing", "expenses", "payroll", "pos"]),
    "expenses": (["employees", "approvals"], ["accounting"]),
    "wallet": ([], ["id_cards", "pos", "invoicing"]),
    "pos": ([], ["inventory", "wallet", "invoicing", "accounting"]),
    "inventory": ([], ["pos"]),
    "assets": ([], ["accounting"]),
    "employees": ([], []),
    "recruitment": (["employees"], ["website"]),
    "time_off": (["employees"], ["attendance", "payroll"]),
    "payroll": (["employees"], ["attendance", "time_off", "expenses", "accounting"]),
    "appraisals": (["employees"], []),
    "approvals": ([], []),
    "sign": ([], []),
    "letters": ([], ["sign", "approvals"]),
    "id_cards": ([], ["students", "employees", "wallet"]),
    "website": ([], []),
    "blog": (["website"], []),
    "elearning": (["academic", "students"], ["teaching_modules", "cbt"]),
    "cbt": (["academic", "students"], ["elearning", "sign"]),
    "library": (["students"], ["employees"]),
    "students": ([], []),
    "attendance": ([], ["students", "employees"]),
    "academic": (["students", "employees"], []),
    "teaching_modules": (["academic"], ["elearning", "cbt"]),
    "counseling": (["students", "employees"], ["student_affairs"]),
    "student_affairs": (["students"], ["employees", "sign"]),
    "industry": (["students"], []),
    "boarding": (["students"], ["wallet", "attendance"]),
    "courses": (["students"], []),
    "pddikti_connector": (["academic"], []),
    "repository": (["academic"], ["journal"]),
    "journal": ([], ["repository"]),
    "quality_assurance": (["academic"], ["lppm_activities"]),
    "lppm_activities": (["employees"], ["quality_assurance"]),
}

CATEGORY = {
    "Finance": "finance",
    "Operations": "operations",
    "HumanResources": "human_resources",
    "Governance": "governance",
    "WebAndLearning": "web_learning",
    "Education": "education",
    "HigherEducation": "higher_education",
}

CONNECTORS = {"pddikti_connector"}

#: Dataset berbagi antar ruang kerja (T-250). Gateway inti
#: (`postren-core/src/sharing.rs`) hanya melayani id yang ada di sini.
SHARING = {
    "students": [
        {
            "id": "students.directory",
            "classification": "personal",
            "modes": ["AGGREGATE", "READ"],
            "default_mode": "OFF",
        }
    ],
    "employees": [
        {
            "id": "employees.directory",
            "classification": "personal",
            "modes": ["AGGREGATE", "READ"],
            "default_mode": "OFF",
        }
    ],
    "invoicing": [
        {
            "id": "invoicing.receivable_summary",
            "classification": "internal",
            "modes": ["AGGREGATE", "READ"],
            "default_mode": "OFF",
        }
    ],
    "academic": [
        {
            "id": "academic.enrollment_stats",
            "classification": "internal",
            "modes": ["AGGREGATE"],
            "default_mode": "OFF",
        }
    ],
}

#: Prasyarat yang boleh dipenuhi pemasangan di yayasan induk (dokumen 09 §9).
INHERITABLE = {("expenses", "approvals")}

#: Rute API per modul (sama dengan `MODULE_ROUTES`/`MODULE_SERVICES` di
#: `postren-shared/src/module_routes.rs`; dijaga uji invarian di Rust).
#: (prefix, layanan, modul pemilik/guard, idempotent).
GUARDED_ROUTES = [
    ("approvals", "mod-approvals", "approvals", False),
    ("sign", "mod-sign", "sign", False),
    ("letters", "mod-letters", "letters", False),
    ("employees", "mod-employees", "employees", False),
    ("students", "mod-students", "students", False),
    ("attendance", "mod-attendance", "attendance", True),
    ("invoicing", "mod-invoicing", "invoicing", True),
    ("id_cards", "mod-id-cards", "id_cards", False),
    ("wallet", "mod-wallet", "wallet", True),
    ("pos", "mod-pos", "pos", True),
    ("inventory", "mod-inventory", "inventory", False),
    ("expenses", "mod-expenses", "expenses", True),
    ("accounting", "mod-accounting", "accounting", False),
    ("assets", "mod-assets", "assets", False),
    ("time_off", "mod-time-off", "time_off", False),
    ("payroll", "mod-payroll", "payroll", False),
    ("recruitment", "mod-recruitment", "recruitment", False),
    ("appraisals", "mod-appraisals", "appraisals", False),
    ("academic", "mod-academic", "academic", False),
    ("teaching_modules", "mod-teaching-modules", "teaching_modules", False),
    ("elearning", "mod-elearning", "elearning", False),
    ("cbt", "mod-cbt", "cbt", False),
    ("counseling", "mod-counseling", "counseling", False),
    ("student_affairs", "mod-student-affairs", "student_affairs", False),
    ("industry", "mod-industry", "industry", False),
    ("library", "mod-library", "library", False),
    ("boarding", "mod-boarding", "boarding", False),
    ("courses", "mod-courses", "courses", False),
    ("website", "mod-website", "website", False),
    ("blog", "mod-website", "blog", False),
    ("pddikti", "mod-pddikti", "pddikti_connector", False),
    ("repository", "mod-repository", "repository", False),
    ("journal", "mod-journal", "journal", False),
    ("qa", "mod-qa", "quality_assurance", False),
    ("lppm", "mod-qa", "lppm_activities", False),
    ("federation", "mod-federation", "federation", False),
    ("higher_ed", "mod-higher-ed", "academic", False),
]

PUBLIC_ROUTES = [
    ("websites", "mod-website", "website"),
    ("repository", "mod-repository", "repository"),
    ("federation", "mod-federation", "federation"),
]


def service_of(module: str) -> str:
    for _, service, owner, _ in GUARDED_ROUTES:
        if owner == module:
            return service
    for _, service, owner in PUBLIC_ROUTES:
        if owner == module:
            return service
    return "mod-" + module.replace("_", "-")


def routes_of(module: str) -> list[dict]:
    """Rute manifest milik modul; `service` hanya ditulis bila modul berbagi layanan."""
    service = service_of(module)
    routes: list[dict] = []
    for prefix, route_service, guard, idempotent in GUARDED_ROUTES:
        if guard != module:
            continue
        entry: dict = {"prefix": prefix, "guard": guard}
        if route_service != service:
            entry["service"] = route_service
        if idempotent:
            entry["idempotent"] = True
        routes.append(entry)
    for prefix, route_service, owner in PUBLIC_ROUTES:
        if owner != module:
            continue
        entry = {"prefix": prefix, "public": True}
        if route_service != service:
            entry["service"] = route_service
        routes.append(entry)
    return routes

#: Kapabilitas yang dibutuhkan modul domain (T-245); penyedia = modul platform.
CAPABILITIES_REQUIRED = {
    "invoicing": [{"capability": "payments.gateway", "optional": True}],
}

#: Modul platform: kapabilitas yang disediakan, tanpa rute/tabel sendiri (T-245).
PLATFORM_MODULES = {
    "files": (
        "Files",
        "Penyimpanan berkas (lokal/S3) untuk lampiran nota, materi, dan repository",
        ["files.storage"],
    ),
    "notifications": (
        "Notifications",
        "Notifikasi in-app, email, dan push ke pengguna",
        ["notifications.send"],
    ),
    "payments_gateway": (
        "Payment Gateway",
        "Adaptor penyedia VA/QRIS: pembuatan tagihan, callback bertanda tangan, rekonsiliasi",
        ["payments.gateway"],
    ),
    "webhooks": (
        "Webhooks",
        "Integrasi keluar/masuk bertanda tangan untuk pihak ketiga",
        ["integration.webhooks"],
    ),
}
PLATFORM_DIR = REPO / "backend" / "crates" / "postren-core" / "platform-modules"
MERGED_MANIFESTS = (
    REPO / "backend" / "crates" / "postren-core" / "src" / "module_manifests.json"
)

#: Izin kasar kode -> aksi manifest `<modul>.<aksi>`.
ACTION = {
    "Manage": ("manage", "Mengelola konfigurasi, pengguna, dan modul."),
    "Approve": ("approve", "Memutuskan permintaan persetujuan."),
    "FinanceRead": ("read", "Membaca data keuangan modul."),
    "FinanceWrite": ("write", "Menulis data keuangan modul."),
    "HrRead": ("read", "Membaca data SDM modul."),
    "HrWrite": ("write", "Menulis data SDM modul."),
    "AcademicRead": ("read", "Membaca data akademik modul."),
    "AcademicWrite": ("write", "Menulis data akademik modul."),
    "CounselingRead": ("read", "Membaca data bimbingan konseling modul."),
    "CounselingWrite": ("write", "Menulis data bimbingan konseling modul."),
    "ContentPublish": ("publish", "Menerbitkan konten publik modul."),
    "PortalSelf": ("portal", "Membaca data milik sendiri dari portal wali/siswa."),
    "SelfService": ("self_service", "Aksi swalayan staf/portal atas identitas token."),
    "LetterProcess": ("letter_process", "Memproses persuratan modul."),
    "StoreSell": ("sell", "Transaksi kasir toko."),
    "StoreManage": ("store_manage", "Mengelola produk dan stok toko."),
    "AssetManage": ("asset_manage", "Mengelola aset dan peminjaman."),
    "PayrollPost": ("payroll_post", "Memposting periode gaji."),
}

SENSITIVE_COLUMNS = {
    "nik",
    "npwp",
    "salary",
    "basic_salary",
    "gross_minor",
    "net_minor",
    "bank_account",
    "account_number",
    "diagnosis",
    "complaint",
    "allergy",
    "medical_notes",
    "blood_type",
}
PERSONAL_COLUMNS = {
    "person_id",
    "student_id",
    "employee_id",
    "user_id",
    "guardian_id",
    "full_name",
    "birth_date",
    "phone",
    "email",
    "address",
    "photo_url",
}
LEDGER_HINTS = ("journal", "payment", "payslip", "wallet", "savings")
AUDIT_HINTS = ("audit", "log", "_logs")


def crate_dir(module: str, facts: dict) -> Path:
    crates = facts["crates"]
    if not crates:
        raise SystemExit(f"modul {module} tanpa crate")
    return CRATES / crates[0]


def legacy_prefix(tables: list[str]) -> str:
    if not tables:
        return ""
    prefix = tables[0]
    for name in tables[1:]:
        while prefix and not name.startswith(prefix):
            prefix = prefix[:-1]
    cut = prefix.rfind("_")
    return prefix[: cut + 1] if cut > 0 else ""


def pii_of(table: dict) -> str:
    name = table["name"]
    columns = set(table["columns"])
    if columns & SENSITIVE_COLUMNS or any(h in name for h in ("counseling", "health", "payroll")):
        return "sensitive"
    if columns & PERSONAL_COLUMNS:
        return "personal"
    return "none"


def table_entry(table: dict) -> dict:
    name = table["name"]
    ledger = any(h in name for h in LEDGER_HINTS)
    entry = {"name": name, "pii": pii_of(table)}
    if ledger:
        entry["ledger"] = True
    if any(h in name for h in AUDIT_HINTS):
        entry["exportable"] = False
    return entry


def permissions_of(module: str, routes: list[dict]) -> list[dict]:
    actions: dict[str, str] = {}
    for route in routes:
        guard = route.get("guard") or {}
        for permission in guard.get("permissions") or []:
            action, description = ACTION.get(permission, (None, None))
            if action is None:
                raise SystemExit(f"izin kode tak dikenal: {permission} ({module})")
            actions.setdefault(action, description)
        if route["path"].startswith("/portal/"):
            actions.setdefault("portal", ACTION["PortalSelf"][1])
        if guard.get("roles") or guard.get("step_role") or guard.get("mode"):
            actions.setdefault(
                "role_access",
                "Akses berbasis peran/langkah alur kerja (bukan izin kasar).",
            )
    entries = []
    for action in sorted(actions):
        entry = {"key": f"{module}.{action}", "description": actions[action]}
        if action == "portal":
            entry["portal"] = True
        entries.append(entry)
    return entries


CORE_REFS = {
    "core_persons": "person",
    "core_org_units": "org_unit",
    "core_units": "org_unit",
    "core_users": "user",
    "core_files": "file",
}

#: Katalog event: satu skema amplop untuk keputusan approval (outbox gateway).
EVENT_SCHEMA = "contracts/approval-envelope.v1.schema.json"
EVENTS_PUBLISHED = {
    "approvals": [
        "approvals.request.submitted.v1",
        "approvals.request.decided.v1",
    ]
}
EVENTS_CONSUMED_BY = ("expenses", "employees", "time_off", "invoicing")


#: Kategori lembaga (dokumen 08 §3.1; DINIYAH dari migrasi 000025).
ALL_CATEGORIES = ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL", "HIGHER_ED"]

#: Modul yang hanya berlaku di perguruan tinggi (dokumen 08 §3.3).
HIGHER_ED_ONLY = {
    "journal",
    "lppm_activities",
    "pddikti_connector",
    "quality_assurance",
    "repository",
}

#: Aturan kecocokan tambahan per modul (dokumen 08 §3.3, T-281).
APPLIES_TO = {
    # PT memakai RPS, bukan CP/ATP/RPP.
    "teaching_modules": {"categories": ["FORMAL", "PESANTREN", "NON_FORMAL"]},
    "student_affairs": {"categories": ["FORMAL", "HIGHER_ED"]},
    # Asrama dan PKL hanya relevan bila lembaga menandai kapabilitasnya.
    "boarding": {"requires_capabilities": ["boarding"]},
    "industry": {"requires_capabilities": ["vocational"]},
}

#: Modul inti yang ditandai `required` di katalog tiap kategori.
FIT_REQUIRED = {"students", "employees", "academic", "invoicing", "approvals"}
#: Modul yang disarankan per kategori (label `recommended`).
FIT_RECOMMENDED = {
    "FORMAL": ["attendance", "library", "counseling"],
    "PESANTREN": ["boarding", "counseling", "attendance"],
    "DINIYAH": ["attendance", "counseling"],
    "NON_FORMAL": ["courses", "attendance"],
    "HIGHER_ED": sorted(HIGHER_ED_ONLY) + ["student_affairs", "counseling"],
}


def applies_of(module: str, default_scopes: list[str] | None = None) -> dict:
    """`applies_to` dari matriks dokumen 08 §3.3 + label `fit` per kategori."""
    spec = APPLIES_TO.get(module, {})
    categories = spec.get("categories") or (
        ["HIGHER_ED"] if module in HIGHER_ED_ONLY else ["*"]
    )
    fit = {}
    for category in ALL_CATEGORIES:
        if categories != ["*"] and category not in categories:
            fit[category] = "hidden"
        elif module in FIT_REQUIRED:
            fit[category] = "required"
        elif module in FIT_RECOMMENDED.get(category, ()):
            fit[category] = "recommended"
        else:
            fit[category] = "optional"
    applies: dict = {
        "scopes": default_scopes or ["foundation", "institution"],
        "categories": categories,
        "fit": fit,
        "platforms": ["web"],
    }
    for key in ("requires_capabilities", "suggested_capabilities", "institution_types"):
        if spec.get(key):
            applies[key] = spec[key]
    return applies


def contracts_of(module: str, requires: list[str]) -> dict:
    contracts: dict = {"api": f"api/{module}.openapi.json"}
    published = EVENTS_PUBLISHED.get(module)
    if published:
        contracts["events_published"] = [
            {"name": name, "schema": EVENT_SCHEMA} for name in published
        ]
    if module in EVENTS_CONSUMED_BY:
        contracts["events_consumed"] = [
            {
                "name": name,
                "from_module": "approvals",
                # Konsumen hanya wajib bila modul memang memprasyaratkan approvals.
                "optional": "approvals" not in requires,
            }
            for name in EVENTS_PUBLISHED["approvals"]
        ]
    return contracts


def manifest_of(module: str, facts: dict) -> dict:
    requires, recommends = TARGET_DEPS.get(module, (facts["depends_on"], []))
    tables = sorted(facts["tables"], key=lambda t: t["name"])
    if not tables:
        raise SystemExit(f"modul {module} tanpa tabel")
    public = sorted(
        {
            rel["to"]
            for rel in facts["incoming_relations"]
            if rel["from_module"] != module
        }
    )
    table_names = {t["name"] for t in tables}
    public = [t for t in public if t in table_names]
    core_refs = sorted(
        {
            CORE_REFS[ref]
            for table in tables
            for column in table["columns"].values()
            if (ref := column.get("references")) in CORE_REFS
        }
    )
    protected = [t["name"] for t in tables if any(h in t["name"] for h in LEDGER_HINTS)]
    idempotent = [r["path"] for r in facts["routes"] if r.get("idempotency")]
    data: dict = {
        "schema": f"m_{module}"[:42],
        "tenant_column": "scope",
        "migrations_dir": "../../migrations",
        "tables": [table_entry(t) for t in tables],
        "public_tables": public,
        "core_references": core_refs,
        "uninstall": {
            "default_policy": "archive",
            "allow_purge": True,
            "protected_tables": protected,
        },
    }
    prefix = legacy_prefix([t["name"] for t in tables])
    if prefix:
        data["legacy_prefix"] = prefix
    dependencies: dict = {
        "requires": [
            {"module": dependency}
            | ({"inheritable": True} if (module, dependency) in INHERITABLE else {})
            for dependency in requires
        ],
        "recommends": [{"module": dependency} for dependency in recommends],
    }
    if module in CAPABILITIES_REQUIRED:
        dependencies["capabilities"] = {"requires": CAPABILITIES_REQUIRED[module]}
    return {
        "$schema": "https://postren.id/schemas/module-manifest/1.json",
        "manifest_version": 1,
        "id": module,
        "name": {"id": facts["name"]},
        "summary": {"id": facts["summary"]},
        "version": VERSION,
        "kind": "connector" if module in CONNECTORS else "domain",
        "publisher": "postren",
        "trust_tier": 0,
        "category": CATEGORY[facts["category"]],
        # Matriks kecocokan dokumen 08 §3.3 (T-281): kategori, jenis, kapabilitas.
        "applies_to": applies_of(module),
        "dependencies": dependencies,
        "runtime": {
            "model": "embedded",
            "min_core": MIN_CORE,
            "api_prefix": api_prefix(facts),
            "service": service_of(module),
            "routes": routes_of(module),
            "isolation": "none",
            "idempotent_paths": idempotent,
        },
        "data": data,
        **({"sharing": {"datasets": SHARING[module]}} if module in SHARING else {}),
        "contracts": contracts_of(module, requires),
        "permissions": permissions_of(module, facts["routes"]),
        "license": {"plan": "free"},
    }


def platform_manifest(module: str, name: str, summary: str, provides: list[str]) -> dict:
    """Modul platform: hanya menyediakan kapabilitas, tanpa rute/tabel (T-245)."""
    return {
        "$schema": "https://postren.id/schemas/module-manifest/1.json",
        "manifest_version": 1,
        "id": module,
        "name": {"id": name},
        "summary": {"id": summary},
        "version": VERSION,
        "kind": "platform",
        "publisher": "postren",
        "trust_tier": 0,
        "category": "platform",
        "applies_to": applies_of(module),
        "dependencies": {"requires": [], "recommends": [], "capabilities": {"provides": provides}},
        "runtime": {
            "model": "embedded",
            "min_core": MIN_CORE,
            "api_prefix": module,
            "routes": [],
            "isolation": "none",
            "idempotent_paths": [],
        },
        "data": {
            "schema": f"m_{module}"[:42],
            "tenant_column": "none",
            "migrations_dir": "../../migrations",
            "tables": [],
            "public_tables": [],
            "core_references": [],
            "uninstall": {
                "default_policy": "deactivate",
                "allow_purge": False,
                "protected_tables": [],
            },
        },
        "contracts": {},
        "permissions": [],
        "license": {"plan": "free"},
    }


def api_prefix(facts: dict) -> str:
    staff = [p for p in facts["prefixes"] if not p.startswith(("/portal/", "/public"))]
    chosen = (staff or facts["prefixes"])[0].lstrip("/")
    return chosen or facts["code"]


def dependency_report(facts_by_module: dict) -> list[str]:
    lines = []
    for module, facts in sorted(facts_by_module.items()):
        requires, _ = TARGET_DEPS.get(module, (facts["depends_on"], []))
        if sorted(requires) != sorted(facts["depends_on"]):
            lines.append(
                f"{module}: saat ini {', '.join(sorted(facts['depends_on'])) or '-'} "
                f"-> target {', '.join(sorted(requires)) or '-'}"
            )
    return lines


def self_check(manifests: dict) -> None:
    """Dependensi target: kode dikenal, tanpa siklus, tidak dobel."""
    codes = set(manifests)
    for module, m in manifests.items():
        requires = [d["module"] for d in m["dependencies"]["requires"]]
        recommends = [d["module"] for d in m["dependencies"]["recommends"]]
        assert not set(requires) & set(recommends), f"{module}: requires & recommends"
        for dep in requires + recommends:
            assert dep in codes, f"{module}: dependensi tak dikenal {dep}"
        assert module not in requires + recommends, f"{module}: bergantung pada diri sendiri"
    state: dict[str, int] = {}

    def visit(node: str, trail: list[str]) -> None:
        if state.get(node) == 2:
            return
        assert state.get(node) != 1, f"siklus requires: {' -> '.join(trail + [node])}"
        state[node] = 1
        for dep in manifests[node]["dependencies"]["requires"]:
            visit(dep["module"], trail + [node])
        state[node] = 2

    for code in codes:
        visit(code, [])


def emit(path: Path, payload, check: bool, written: int, stale: int) -> tuple[int, int]:
    text = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
    current = path.read_text(encoding="utf-8") if path.exists() else None
    if current == text:
        return written, stale
    if check:
        print(f"BASI {path.relative_to(REPO)}")
        return written, stale + 1
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return written + 1, stale


def main(argv: list[str]) -> int:
    check = "--check" in argv
    module_facts.main()
    facts_by_module = json.loads(FACTS.read_text(encoding="utf-8"))["modules"]
    manifests = {
        module: manifest_of(module, facts) for module, facts in facts_by_module.items()
    }
    self_check(manifests)

    written = stale = 0
    for module, manifest in sorted(manifests.items()):
        path = crate_dir(module, facts_by_module[module]) / f"{module}.module.json"
        written, stale = emit(path, manifest, check, written, stale)

    # T-245: modul platform tanpa crate sendiri; manifest ditulis di samping inti.
    platform = {
        module: platform_manifest(module, *values)
        for module, values in PLATFORM_MODULES.items()
    }
    self_check(platform)
    for module, manifest in sorted(platform.items()):
        path = PLATFORM_DIR / f"{module}.module.json"
        written, stale = emit(path, manifest, check, written, stale)

    # Katalog runtime: konstanta bawaan untuk registri (fallback + kapabilitas).
    merged = [manifests[module] for module in sorted(manifests)] + [
        platform[module] for module in sorted(platform)
    ]
    written, stale = emit(MERGED_MANIFESTS, merged, check, written, stale)

    report = dependency_report(facts_by_module)
    print(
        f"manifest: {len(manifests)} + platform: {len(platform)}; "
        f"ditulis: {written}; basi: {stale}"
    )
    print(f"koreksi dependensi (dokumen 09 bagian 9): {len(report)}")
    for line in report:
        print(f"  {line}")
    if check and stale:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
