#!/usr/bin/env python3
"""Bangkitkan `module.json` v1 tiap modul dari kode.

Sumber kebenaran: `module_facts.py` (kode Rust + migrasi + rujukan UI).
Keluaran: `backend/crates/modules/mod-<x>/<id>.module.json` — satu paket per
modul, di crate pemiliknya (skema v1: `docs/system-analysis/specs/`).

Dependensi `requires` diambil dari `ModuleCode::depends_on` (kode, sumber kebenaran
runtime; lewat `module_facts`). Usulan koreksi dokumen 09 bagian 9 berstatus
usulan dan belum disetujui, jadi tidak dipakai di sini; `recommends` tetap dari
tabel di bawah karena tidak ada di kode.

Pemakaian:
    python tools/gen/gen_module_manifests.py            # tulis manifest
    python tools/gen/gen_module_manifests.py --check    # fails when stale
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ANALYSIS = REPO / "tools" / "analysis"
GEN = REPO / "tools" / "gen"
CRATES = REPO / "backend" / "crates" / "modules"
FACTS = ANALYSIS / "out" / "module_facts.json"

sys.path[:0] = [str(HERE), str(ANALYSIS), str(GEN), str(REPO / "tools" / "check")]
import module_facts  # noqa: E402

VERSION = "0.1.0"
MIN_CORE = ">=0.1.0"

#: (requires, recommends) — only `recommends` is used; `requires` is ignored
#: and taken from the code. Source of `recommends`: document 09 part 9 (proposal, not yet
#: approved). Platform module names that do not exist yet (`notifications`, `ai`,
#: `scheduler`) are intentionally dropped.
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
    "counseling": (["students", "employees"], ["student_affairs", "discipline"]),
    # Violation points stand alone, linked to BK through referrals.
    "discipline": (["students"], ["counseling"]),
    "student_affairs": (["students"], ["employees", "sign"]),
    "evote": (["students"], []),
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
    "Integration": "integration",
}

CONNECTORS = {"pddikti_connector", "dapodik_emis", "whatsapp", "ai_assistant", "google_workspace"}

#: Datasets shared between workspaces. The core gateway
#: (`edutren-core/src/sharing.rs`) only serves the ids listed here.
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

#: Prerequisites that may be met by installation in the parent foundation (document 09 §9).
INHERITABLE = {("expenses", "approvals")}

#: API routes per module (the same as `MODULE_ROUTES`/`MODULE_SERVICES` in
#: `edutren-shared/src/module_routes.rs`; guarded by invariant tests in Rust).
#: (prefix, service, owning/guard module, idempotent).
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
    ("evote", "mod-evote", "evote", False),
    ("discipline", "mod-discipline", "discipline", False),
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
    ("alumni", "mod-services", "alumni", False),
    ("installments", "mod-services", "installments", False),
    ("ziswaf", "mod-services", "ziswaf", False),
    ("cooperative", "mod-services", "cooperative", False),
    ("parent_shop", "mod-services", "parent_shop", False),
    ("guest_house", "mod-services", "guest_house", False),
    ("kiosk", "mod-services", "kiosk", False),
    ("transport", "mod-services", "transport", False),
    ("front_office", "mod-services", "front_office", False),
    ("obe", "mod-services", "obe", False),
    ("open_api", "mod-services", "open_api", False),
    ("dapodik_emis", "mod-integrations", "dapodik_emis", False),
    ("whatsapp", "mod-integrations", "whatsapp", False),
    ("ai_assistant", "mod-integrations", "ai_assistant", False),
    ("google_workspace", "mod-google-workspace", "google_workspace", False),
]

PUBLIC_ROUTES = [
    ("websites", "mod-website", "website"),
    ("repository", "mod-repository", "repository"),
    ("federation", "mod-federation", "federation"),
    ("verify", "mod-sign", "sign"),
    ("id-cards", "mod-id-cards", "id_cards"),
    ("journals", "mod-journal", "journal"),
    ("payments", "mod-invoicing", "invoicing"),
    ("ppdb", "mod-students", "students"),
    ("kiosk", "mod-services", "kiosk"),
]


#: Facet modules (parent features split into their own modules), read from
#: `edutren-shared/src/facets.rs` through `module_facts`. Facets have no route prefix
#: of their own; their routes are served by the parent module's service.
FACETS: dict[str, dict] = {}


def facets() -> dict[str, dict]:
    """Faset dari `module_facts.json`, dimuat sekali bila belum dimuat `main`."""
    if not FACETS and FACTS.exists():
        load_facets(json.loads(FACTS.read_text(encoding="utf-8"))["modules"])
    return FACETS


def service_of(module: str) -> str:
    if module in facets():
        return service_of(FACETS[module]["host"])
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

#: Capabilities needed by domain modules; provider = platform module.
CAPABILITIES_REQUIRED = {
    "invoicing": [{"capability": "payments.gateway", "optional": True}],
    "payments": [{"capability": "payments.gateway", "optional": True}],
    "open_api": [{"capability": "integration.webhooks", "optional": True}],
    "whatsapp": [{"capability": "notifications.send", "optional": True}],
    "google_workspace": [{"capability": "notifications.send", "optional": True}],
}

#: Platform modules: the capabilities they provide, without routes/tables of their own.
PLATFORM_MODULES = {
    "files": (
        "Penyimpanan berkas",
        "Penyimpanan berkas (lokal/S3) untuk lampiran nota, materi, dan repository",
        ["files.storage"],
    ),
    "notifications": (
        "Notifikasi",
        "Notifikasi in-app, email, dan push ke pengguna",
        ["notifications.send"],
    ),
    "payments_gateway": (
        "Gerbang pembayaran",
        "Adaptor penyedia VA/QRIS: pembuatan tagihan, callback bertanda tangan, rekonsiliasi",
        ["payments.gateway"],
    ),
    "webhooks": (
        "Webhook",
        "Integrasi keluar/masuk bertanda tangan untuk pihak ketiga",
        ["integration.webhooks"],
    ),
}
PLATFORM_DIR = REPO / "backend" / "crates" / "edutren-core" / "platform-modules"
MERGED_MANIFESTS = (
    REPO / "backend" / "crates" / "edutren-modhost" / "src" / "module_manifests.json"
)

#: Coarse code permission -> manifest action `<module>.<action>`.
ACTION = {
    "Manage": ("manage", "Mengelola konfigurasi, pengguna, dan modul."),
    "Approve": ("approve", "Memutuskan permintaan persetujuan."),
    "FinanceRead": ("read", "Membaca data keuangan modul."),
    "FinanceWrite": ("write", "Menulis data keuangan modul."),
    "HrRead": ("read", "Membaca data SDM modul."),
    "HrWrite": ("write", "Menulis data SDM modul."),
    "AcademicRead": ("read", "Membaca data akademik modul."),
    "AcademicWrite": ("write", "Menulis data akademik modul."),
    "TeachingRead": ("teaching_read", "Membaca nilai, hasil belajar, dan jawaban ujian."),
    "TeachingWrite": ("teaching_write", "Mengisi nilai, hasil belajar, dan soal ujian."),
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
#: Sealed credentials stay on the server: never in a module archive, never removed by an import.
CREDENTIAL_TABLES = {"gws_connections", "gws_domains", "mod_payment_gateways"}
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

#: Event catalog (gateway outbox). Schemas live in the publisher package.
#: - approvals: one envelope schema for approval decisions.
#: - discipline: Violation Point record referral to BK.
EVENT_SCHEMA = "contracts/approval-envelope.v1.schema.json"
EVENTS_PUBLISHED = {
    "approvals": [
        "approvals.request.submitted.v1",
        "approvals.request.decided.v1",
    ],
    "discipline": ["discipline.point.referred.v1"],
}
EVENT_SCHEMAS = {
    "approvals": EVENT_SCHEMA,
    "discipline": "contracts/discipline-referral.v1.schema.json",
}
EVENTS_CONSUMED_BY = ("expenses", "employees", "time_off", "invoicing")
#: Consumers outside approvals: module -> publishers whose events are consumed.
#: BK does not require Violation Points, so its consumption is optional.
EVENTS_CONSUMED_FROM = {"counseling": ("discipline",)}


#: Institution categories (document 08 §3.1; DINIYAH from migration 000025).
ALL_CATEGORIES = ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL", "HIGHER_ED"]

#: Modules that only apply to higher education (document 08 §3.3).
HIGHER_ED_ONLY = {
    "journal",
    "lppm_activities",
    "pddikti_connector",
    "quality_assurance",
    "repository",
    # 63 modules: lectures and the OBE curriculum.
    "course_registration",
    "thesis",
    "lecturer_workload",
    "obe",
}

#: Extra fit rules per module (document 08 §3.3).
#: K-51: institution operational modules that may not be enabled in a foundation
#: workspace (only `institution`). Shared cross-institution modules (including
#: `wallet`, `cashless_card`, `id_cards`, `attendance`, HR modules) and basic data /
#: summary finance modules (`invoicing`, `accounting`, `approvals`, `website`, `sign`,
#: `letters`, `employees`, `students`, ...) apply at both scales and propagate from
#: foundation to child institutions via `SHARED_FOUNDATION_MODULES` in `registry.rs`.
INSTITUTION_ONLY = {
    "boarding",
    "cbt",
    "discipline",
    "counseling",
    "courses",
    "elearning",
    "evote",
    "student_affairs",
    "teaching_modules",
    "library",
    "pos",
    "inventory",
    "assets",
    "industry",
    # 63 modules: operational services of one institution.
    "alumni",
    "parent_shop",
    "guest_house",
    "kiosk",
    "transport",
    "front_office",
    "dapodik_emis",
}

APPLIES_TO = {
    # Higher education uses RPS, not CP/ATP/RPP.
    "teaching_modules": {"categories": ["FORMAL", "PESANTREN", "NON_FORMAL"]},
    "student_affairs": {"categories": ["FORMAL", "HIGHER_ED"]},
    "evote": {"categories": ["FORMAL", "HIGHER_ED"]},
    # Dapodik for schools, EMIS for madrasahs and pesantren.
    "dapodik_emis": {"categories": ["FORMAL", "PESANTREN", "DINIYAH"]},
    # Report cards for school/madrasah/diniyah; higher education uses KHS.
    "report_cards": {"categories": ["FORMAL", "PESANTREN", "DINIYAH", "NON_FORMAL"]},
    # Dormitories and internships (PKL) are only relevant when the institution marks the capability.
    "boarding": {"requires_capabilities": ["boarding"]},
    "industry": {"requires_capabilities": ["vocational"]},
}

#: Core modules marked `required` in each category's catalog.
FIT_REQUIRED = {"students", "employees", "academic", "invoicing", "approvals"}
#: Recommended modules per category (the `recommended` label).
FIT_RECOMMENDED = {
    "FORMAL": ["attendance", "library", "counseling"],
    "PESANTREN": ["boarding", "counseling", "attendance"],
    "DINIYAH": ["attendance", "counseling"],
    "NON_FORMAL": ["courses", "attendance"],
    "HIGHER_ED": sorted(HIGHER_ED_ONLY) + ["student_affairs", "counseling"],
}


def applies_of(module: str, default_scopes: list[str] | None = None) -> dict:
    """`applies_to` dari matriks dokumen 08 §3.3 + label `fit` per kategori."""
    if module in facets() and module not in APPLIES_TO and module not in HIGHER_ED_ONLY:
        # A facet applies where its parent module applies.
        host = FACETS[module]["host"]
        applies = applies_of(host, default_scopes)
        applies["fit"] = {
            category: ("hidden" if fit == "hidden" else "optional")
            for category, fit in applies["fit"].items()
        }
        return applies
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
    if "scopes" in spec:
        scopes = spec["scopes"]
    elif module in INSTITUTION_ONLY:
        scopes = ["institution"]
    else:
        scopes = default_scopes or ["foundation", "institution"]
    applies: dict = {
        "scopes": scopes,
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
            {"name": name, "schema": EVENT_SCHEMAS[module]} for name in published
        ]
    sources = (("approvals",) if module in EVENTS_CONSUMED_BY else ()) + tuple(
        EVENTS_CONSUMED_FROM.get(module, ())
    )
    if sources:
        contracts["events_consumed"] = [
            {
                "name": name,
                "from_module": source,
                # A consumer is only required when the module really requires the publisher.
                "optional": source not in requires,
            }
            for source in sources
            for name in EVENTS_PUBLISHED[source]
        ]
    return contracts


VIEW_SLUGS_TS = REPO / "frontend/apps/web/src/lib/app/viewSlugs.ts"


def _slug_table(source: str, name: str) -> dict[str, str]:
    """Baca objek `const NAME: Record<string, string> = {...}` dari viewSlugs.ts."""
    import re

    start = source.index(f"const {name}")
    body = source[source.index("{", start) + 1 : source.index("\n};", start)]
    pairs = re.findall(r'^\t"?([^":\n]+)"?:\s*"([^"]+)",', body, re.M)
    return dict(pairs)


def view_slugs() -> tuple[dict[str, str], dict[str, str]]:
    """Slug URL Inggris per layar, sama dengan `viewSlug()` di web (K-52)."""
    source = VIEW_SLUGS_TS.read_text(encoding="utf-8")
    return _slug_table(source, "MODULE_SLUG"), _slug_table(source, "KEY_SLUG")


def view_slug(module: str, key: str) -> str:
    module_slug, key_slug = VIEW_SLUGS
    return module_slug.get(f"{module}/{key}") or key_slug.get(key) or key


VIEW_SLUGS = view_slugs()


def ui_of(module: str, facts: dict) -> dict | None:
    """`ui.web` dari registri UI web (K-A audit navigasi 1797561512).

    Manifest menjadi sumber menu dan halaman modul; registri web tetap menjadi
    penimpa visual (kolom, formulir). Menu pertama = beranda modul (ikon modul),
    lalu satu entri per layar yang tidak tersembunyi. `permission` adalah kunci
    izin manifest (`library.read`): izin kasar layar (`ACADEMIC_READ`) dipetakan
    lewat `ACTION`; yang tidak dideklarasikan modul dilewati (API tetap menjaga).
    """
    config = facts.get("web_config")
    if not config:
        return None
    declared = {entry["key"] for entry in permissions_of(module, facts["routes"])}
    # Cross-module screens (e.g. tables owned by another module) do not name an entity:
    # the gateway only accepts entities that really are this module's tables.
    owned = {table["name"] for table in facts["tables"]}

    def permission_key(coarse: list[str]) -> str | None:
        for code in coarse:
            variant = "".join(part.capitalize() for part in code.lower().split("_"))
            action = ACTION.get(variant, (None, None))[0]
            if action and f"{module}.{action}" in declared:
                return f"{module}.{action}"
        return None

    base = f"/modules/{module}"
    home: dict = {"id": "home", "label": {"id": config["title"]}, "route": base, "order": 0}
    if config.get("icon"):
        home["icon"] = config["icon"]
    menu = [home]
    pages = []
    for index, view in enumerate(config["views"], start=1):
        route = f"{base}/{view_slug(module, view['key'])}"
        page: dict = {"id": view["key"], "type": "list", "route": route}
        if view.get("table") in owned:
            page["entity"] = view["table"]
        if permission := permission_key(view.get("read") or []):
            page["permission"] = permission
        pages.append(page)
        if view.get("hidden"):
            continue
        item: dict = {
            "id": view["key"],
            "label": {"id": view.get("label") or view["key"]},
            "route": route,
            "order": index,
        }
        if permission := permission_key(view.get("read") or []):
            item["permission"] = permission
        menu.append(item)
    return {"web": {"menu": menu, "pages": pages}}


def manifest_of(module: str, facts: dict) -> dict:
    requires = facts["depends_on"]
    # Modules already required by code are not listed again as recommendations.
    _, recommends_all = TARGET_DEPS.get(module, ([], []))
    recommends = [r for r in recommends_all if r not in requires]
    tables = sorted(facts["tables"], key=lambda t: t["name"])
    facet = facts.get("facet")
    if not tables and not facet:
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
    protected = [
        t["name"]
        for t in tables
        if t["name"] in CREDENTIAL_TABLES or any(h in t["name"] for h in LEDGER_HINTS)
    ]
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
    if facet:
        # Facet data lives in the parent module's schema; uninstalling a facet only closes
        # its access, it does not archive or delete the parent's data.
        data["schema"] = f"m_{facet['host']}"[:42]
        data["host_module"] = facet["host"]
        data["uninstall"] = {
            "default_policy": "deactivate",
            "allow_purge": False,
            "protected_tables": [],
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
        "$schema": "https://edutren.id/schemas/module-manifest/1.json",
        "manifest_version": 1,
        "id": module,
        "name": {"id": facts["name"]},
        "summary": {"id": facts["summary"]},
        "version": VERSION,
        "kind": "connector" if module in CONNECTORS else "domain",
        "publisher": "edutren",
        "trust_tier": 0,
        "category": CATEGORY[facts["category"]],
        # Document 08 §3.3 fit matrix: category, type, capability.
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
        **({"ui": ui} if (ui := ui_of(module, facts)) else {}),
        "license": {"plan": "free"},
    }


def platform_manifest(module: str, name: str, summary: str, provides: list[str]) -> dict:
    """Modul platform: hanya menyediakan kapabilitas, tanpa rute/tabel."""
    return {
        "$schema": "https://edutren.id/schemas/module-manifest/1.json",
        "manifest_version": 1,
        "id": module,
        "name": {"id": name},
        "summary": {"id": summary},
        "version": VERSION,
        "kind": "platform",
        "publisher": "edutren",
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


def load_facets(facts_by_module: dict) -> None:
    FACETS.clear()
    for module, facts in facts_by_module.items():
        if facts.get("facet"):
            FACETS[module] = facts["facet"]


def api_prefix(facts: dict) -> str:
    staff = [p for p in facts["prefixes"] if not p.startswith(("/portal/", "/public"))]
    chosen = (staff or facts["prefixes"])[0].lstrip("/")
    return chosen or facts["code"]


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
    load_facets(facts_by_module)
    manifests = {
        module: manifest_of(module, facts) for module, facts in facts_by_module.items()
    }
    self_check(manifests)

    written = stale = 0
    for module, manifest in sorted(manifests.items()):
        path = crate_dir(module, facts_by_module[module]) / f"{module}.module.json"
        written, stale = emit(path, manifest, check, written, stale)

    # Platform modules without their own crate; the manifest is written next to the core.
    platform = {
        module: platform_manifest(module, *values)
        for module, values in PLATFORM_MODULES.items()
    }
    self_check(platform)
    for module, manifest in sorted(platform.items()):
        path = PLATFORM_DIR / f"{module}.module.json"
        written, stale = emit(path, manifest, check, written, stale)

    # Runtime catalog: built-in constants for the registry (fallback + capabilities).
    merged = [manifests[module] for module in sorted(manifests)] + [
        platform[module] for module in sorted(platform)
    ]
    written, stale = emit(MERGED_MANIFESTS, merged, check, written, stale)

    print(
        f"manifest: {len(manifests)} + platform: {len(platform)}; "
        f"ditulis: {written}; basi: {stale}"
    )
    if check and stale:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
