import re, glob, collections, json

from pathlib import Path
REPO = Path(__file__).resolve().parents[2]
OUT_DIR = REPO / "tools" / "analysis" / "out"
MIG = str(REPO / "backend" / "migrations") + "/"


def owner(t):
    if t.startswith("core_"):
        return "core"
    m = {
        "mod_approval": "approvals", "mod_sign": "sign", "mod_letters": "letters",
        "mod_employee": "employees", "mod_applicants": "recruitment",
        "mod_leave": "time_off", "mod_time_off": "time_off", "mod_substitute": "time_off",
        "mod_payroll": "payroll", "mod_payslips": "payroll", "mod_appraisal": "appraisals",
        "mod_students": "students", "mod_attendance": "attendance", "mod_invoice": "invoicing", "mod_billing": "invoicing", "mod_payment": "invoicing",
        "mod_account": "accounting", "mod_journal": "accounting", "mod_budgets": "accounting",
        "mod_expense": "expenses", "mod_wallet": "wallet", "mod_savings": "wallet",
        "mod_pos": "pos", "mod_inventory": "inventory", "mod_asset": "assets", "mod_id_card": "id_cards",
        "cur_teaching": "teaching_modules", "cur_curricula": "academic",
        "edu_dorm": "boarding", "edu_tahfidz": "boarding", "edu_leave_permits": "boarding", "edu_health": "boarding",
        "edu_": "academic", "grd_": "academic", "rpt_": "academic",
        "lms_": "elearning", "cbt_": "cbt", "bk_": "counseling", "saf_evote_": "evote", "saf_discipline_": "discipline", "saf_warning_": "discipline", "saf_": "student_affairs",
        "ind_": "industry", "lib_": "library", "pt_": "higher_ed", "pddikti_": "pddikti",
        "repo_": "repository", "jrn_": "journal", "qa_": "quality_assurance", "lppm_": "lppm",
        "cms_blog": "blog", "cms_": "website",
        "ppdb_": "students", "stu_": "students",
        "hr_": "employees", "ltr_": "letters", "crs_": "courses",
        "pos_": "pos", "pst_": "boarding", "fed_": "federation",
        # 63 modules (migrations 000100-000114).
        "alm_": "alumni", "ins_": "installments", "zis_": "ziswaf",
        "kop_": "cooperative", "shp_": "parent_shop", "gst_": "guest_house", "ksk_": "kiosk",
        "trn_": "transport", "fo_": "front_office", "obe_": "obe", "oapi_": "open_api",
        "dpd_": "dapodik_emis", "wa_": "whatsapp", "ai_": "ai_assistant",
        "gws_": "google_workspace",
    }
    for k in sorted(m, key=len, reverse=True):
        if t.startswith(k):
            return m[k]
    return "?"


def scan():
    """Kembalikan (tables, fks): tables = {nama: pemilik}, fks = [(tabel, kolom, tabel_ref, berkas)].

    `ALTER TABLE ... DROP CONSTRAINT` pada migrasi baru menghapus FK yang
    ditambahkan migrasi lama; nama constraint bawaan PostgreSQL
    (`<tabel>_<kolom>_fkey`) dipakai untuk mencocokkan kolomnya.
    """
    tables = {}
    fks = []
    dropped = set()
    for f in sorted(glob.glob(MIG + "*.sql")):
        s = open(f, encoding="utf-8").read()
        for m in re.finditer(r"CREATE TABLE(?: IF NOT EXISTS)? (?:[a-z_0-9]+\.)?([a-z_0-9]+)\s*\((.*?)\n\)(?:\s*PARTITION[^;]*)?;", s, re.S):
            t = m.group(1)
            tables[t] = owner(t)
            for r in re.finditer(r"([a-z_0-9]+)\s+UUID[^,\n]*REFERENCES ([a-z_0-9]+)\s*\(", m.group(2)):
                fks.append((t, r.group(1), r.group(2), f.split("/")[-1]))
        for m in re.finditer(r"ALTER TABLE (?:[a-z_0-9]+\.)?([a-z_0-9]+)\s+ADD COLUMN(?: IF NOT EXISTS)? ([a-z_0-9]+) UUID[^;,]*REFERENCES ([a-z_0-9]+)\s*\(", s):
            fks.append((m.group(1), m.group(2), m.group(3), f.split("/")[-1]))
        for m in re.finditer(r"ALTER TABLE (?:[a-z_0-9]+\.)?([a-z_0-9]+)\s+DROP CONSTRAINT(?: IF EXISTS)? ([a-z_0-9]+)", s, re.I):
            dropped.add((m.group(1), m.group(2)))
    if dropped:
        fks = [
            fk for fk in fks
            if (fk[0], f"{fk[0]}_{fk[1]}_fkey") not in dropped
        ]
    return tables, fks


def main():
    tables, fks = scan()
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    unk = sorted(t for t, o in tables.items() if o == "?")
    cross = collections.defaultdict(list)
    core_refs = 0
    for t, c, ref, f in fks:
        a, b = owner(t), owner(ref)
        if a == b:
            continue
        if b == "core":
            core_refs += 1
            continue
        cross[(a, b)].append(f"{t}.{c}")
    print("tables:", len(tables), "unmapped:", unk)
    print("FKs total:", len(fks), "| to core:", core_refs, "| cross-module (non-core):", sum(len(v) for v in cross.values()))
    print("module pairs:", len(cross))
    for (a, b), v in sorted(cross.items()):
        print(f"  {a} -> {b}: {', '.join(v)}")
    json.dump({f"{a}->{b}": v for (a, b), v in cross.items()},
              open(OUT_DIR / "fk_cross.json", "w"))


if __name__ == "__main__":
    main()
