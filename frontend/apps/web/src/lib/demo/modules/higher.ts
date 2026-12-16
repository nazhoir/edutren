import type { ModuleUi } from "./types";

export const HIGHER_MODULES: ModuleUi[] = [
	{
		code: "pddikti_connector",
		label: "Konektor PDDIKTI",
		icon: "refresh",
		description: "Sinkron Neo Feeder / EMIS Pendis: konfigurasi bridge, pre-flight, job kirim/tarik, dan pemetaan ID.",
		units: ["HIGHER_ED"],
		views: [
			{ key: "sinkronisasi", table: "pddikti_sync_jobs", label: "Dasbor sinkron", singular: "Sinkron", icon: "activity", custom: "pddikti/dashboard", read: "MANAGE", write: "MANAGE" },
			{ key: "job", table: "pddikti_sync_jobs", label: "Job sinkron", singular: "Job", icon: "list", columns: ["created_at", "config_id", "direction", "total_rows", "error_rows", "transport_status", "status"], filters: ["status", "direction"], sort: { field: "created_at", dir: "desc" }, read: "MANAGE", write: "MANAGE", detailPanel: "pddikti/job-errors", fields: { payload: { kind: "json" }, errors: { kind: "json" } } },
			{ key: "konfigurasi", table: "pddikti_sync_configs", label: "Konfigurasi bridge", singular: "Konfigurasi", icon: "settings", columns: ["entity", "feeder_mode", "endpoint_url", "is_active"], filters: ["feeder_mode", "is_active"], read: "MANAGE", write: "MANAGE", fields: { bridge_token_ciphertext: { kind: "password", label: "Token bridge", hint: "Disimpan terenkripsi AES-256-GCM; tidak pernah ditampilkan ulang.", hidden: false } } },
			{ key: "pemetaan", table: "pddikti_entity_mappings", label: "Pemetaan ID", singular: "Pemetaan", icon: "link", columns: ["entity", "local_uuid", "pddikti_uuid"], filters: ["entity"], readonly: true, read: "MANAGE" },
		],
	},
	{
		code: "lppm_activities",
		label: "LPPM & Kegiatan",
		icon: "flask",
		description: "Hibah penelitian dan PKM, luaran/HKI, ringkasan BKD dosen, dan kegiatan kampus sebagai bukti SPMI.",
		units: ["HIGHER_ED"],
		views: [
			{ key: "hibah", table: "lppm_grants", label: "Hibah", singular: "Hibah", icon: "flask", columns: ["title", "scheme", "leader_employee_id", "budget", "status"], search: ["title"], filters: ["status", "scheme"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { leader_employee_id: { kind: "person", ref: "mod_employees", label: "Ketua peneliti" }, budget: { kind: "decimal", label: "Anggaran (Rp)", hint: "Target: disimpan sebagai *_minor (gap G-01)." }, contract_file_key: { kind: "file" } }, children: [{ table: "lppm_outputs_hki", fk: "grant_id", label: "Luaran", columns: ["output_type", "title", "identifier"], create: true }] },
			{ key: "luaran", table: "lppm_outputs_hki", label: "Luaran & HKI", singular: "Luaran", icon: "award", columns: ["output_type", "title", "identifier", "published_on"], filters: ["output_type"], search: ["title", "identifier"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { evidence_key: { kind: "file" } } },
			{ key: "bkd", table: "lppm_bkd_summaries", label: "BKD dosen", singular: "BKD", icon: "table", custom: "lppm/bkd", read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "bkd-data", table: "lppm_bkd_summaries", label: "Data BKD", singular: "BKD", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { employee_id: { kind: "person", ref: "mod_employees" }, sister_payload: { kind: "json" } } },
			{ key: "kegiatan", table: "lppm_campus_activities", label: "Kegiatan kampus", singular: "Kegiatan", icon: "calendar", columns: ["title", "activity_date", "budget", "evidence_standard_id", "status"], filters: ["status"], search: ["title"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { budget: { kind: "decimal", label: "Anggaran (Rp)" }, photo_key: { kind: "file", accept: "image/*" }, report_file_key: { kind: "file" } } },
		],
	},
	{
		code: "journal",
		label: "Jurnal Ilmiah",
		icon: "book",
		description: "Jurnal kampus gaya OJS: terbitan, naskah, telaah double-blind, keputusan editor, dan publikasi.",
		units: ["HIGHER_ED"],
		views: [
			{ key: "naskah-papan", table: "jrn_submissions", label: "Papan naskah", singular: "Naskah", icon: "kanban", custom: "journal/board", read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "naskah", table: "jrn_submissions", label: "Naskah", singular: "Naskah", icon: "file-text", columns: ["title", "author_name", "journal_id", "submitted_at", "status"], search: ["title", "author_name"], filters: ["status", "journal_id"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { abstract: { kind: "textarea", rows: 6 }, author_email: { kind: "email" } }, children: [{ table: "jrn_peer_reviews", fk: "submission_id", label: "Review", columns: ["reviewer_ref", "due_on", "recommendation", "completed_at"], create: true }] },
			{ key: "review", table: "jrn_peer_reviews", label: "Review", singular: "Review", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" },
			{ key: "jurnal", table: "jrn_journals", label: "Jurnal", singular: "Jurnal", icon: "book", columns: ["name", "issn", "eissn", "doi_prefix"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "jrn_issues", fk: "journal_id", label: "Terbitan", columns: ["volume", "number", "year", "published_on"], create: true }] },
			{ key: "terbitan", table: "jrn_issues", label: "Terbitan", singular: "Terbitan", icon: "layers", columns: ["journal_id", "volume", "number", "year", "published_on"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "jrn_submissions", fk: "issue_id", label: "Artikel", columns: ["title", "author_name", "status"] }] },
		],
	},
	{
		code: "repository",
		label: "Repositori",
		icon: "archive",
		description: "Repositori karya ilmiah (skripsi, tesis, disertasi) dengan OAI-PMH Dublin Core dan akses per bab.",
		units: ["HIGHER_ED"],
		views: [
			{ key: "karya", table: "repo_items", label: "Karya ilmiah", singular: "Karya", icon: "archive", columns: ["title", "item_type", "authors", "status"], search: ["title", "authors", "keywords"], filters: ["status", "item_type"], read: "ACADEMIC_READ", write: "CONTENT_PUBLISH", fields: { dc_metadata: { kind: "json", label: "Metadata Dublin Core" }, thesis_id: { kind: "entity", ref: "pt_theses" } }, children: [{ table: "repo_item_files", fk: "item_id", label: "Berkas per bab", columns: ["chapter", "access_level", "embargo_until"], create: true }] },
			{ key: "berkas", table: "repo_item_files", label: "Berkas", singular: "Berkas", hidden: true, read: "ACADEMIC_READ", write: "CONTENT_PUBLISH", fields: { file_key: { kind: "file", accept: "application/pdf" } } },
		],
	},
	{
		code: "quality_assurance",
		label: "SPMI & SPME",
		icon: "shield-check",
		description: "Dokumen SPMI berversi, siklus AMI, temuan dan PTK, RTM, akreditasi, dan snapshot LKPS.",
		units: ["HIGHER_ED"],
		views: [
			{ key: "dokumen", table: "qa_spmi_standards", label: "Dokumen SPMI", singular: "Dokumen", icon: "file-text", columns: ["doc_type", "title", "version", "approved_on"], filters: ["doc_type"], search: ["title"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { file_key: { kind: "file", accept: "application/pdf" } } },
			{ key: "ami", table: "qa_ami_cycles", label: "Siklus AMI", singular: "Siklus", icon: "refresh", columns: ["name", "starts_on", "ends_on", "status"], filters: ["status"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "qa_ami_findings", fk: "cycle_id", label: "Temuan", columns: ["finding_type", "description", "status"], create: true }, { table: "qa_rtm_minutes", fk: "cycle_id", label: "RTM", columns: ["held_on", "minutes"], create: true }] },
			{ key: "temuan", table: "qa_ami_findings", label: "Temuan", singular: "Temuan", icon: "search", columns: ["cycle_id", "finding_type", "description", "standard_id", "status"], filters: ["status", "finding_type"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", children: [{ table: "qa_ptk_actions", fk: "finding_id", label: "PTK", columns: ["action", "verified_at", "verified_by"], create: true }] },
			{ key: "ptk", table: "qa_ptk_actions", label: "Tindakan koreksi", singular: "PTK", hidden: true, read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { evidence_key: { kind: "file" } } },
			{ key: "rtm", table: "qa_rtm_minutes", label: "RTM", singular: "RTM", icon: "users", columns: ["held_on", "cycle_id", "minutes"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", fields: { attendees: { kind: "tags", label: "Peserta" }, minutes: { kind: "richtext", rows: 8 } } },
			{ key: "akreditasi", table: "qa_spme_accreditations", label: "Akreditasi", singular: "Akreditasi", icon: "award", columns: ["instrument", "score", "status", "created_at"], filters: ["status", "instrument"], read: "ACADEMIC_READ", write: "ACADEMIC_WRITE", detailPanel: "qa/lkps", children: [{ table: "qa_lkps_snapshots", fk: "accreditation_id", label: "Tabel LKPS", columns: ["table_code", "generated_at", "source_modules"] }], fields: { ledger: { kind: "json" } } },
			{ key: "lkps", table: "qa_lkps_snapshots", label: "LKPS", singular: "LKPS", hidden: true, readonly: true, read: "ACADEMIC_READ" },
		],
	},
];
