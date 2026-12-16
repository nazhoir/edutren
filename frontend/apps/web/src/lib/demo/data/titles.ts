// Judul tampilan per baris dan label rujukan FK.
import { DAY_NAMES, enumLabel } from "../core/labels";
import { dateId, minutesToClock, periodLabel, rupiah } from "../core/format";
import type { Row } from "../core/types";
import { db } from "./db.svelte";

const s = (v: unknown): string => (v === null || v === undefined ? "" : String(v));

function name(table: string, id: unknown): string {
	const row = db.get(table, id);
	return row ? titleOf(table, row) : "—";
}

/** Pemilik baris berbasis person_id + person_type (dompet, presensi, kartu). */
export function holderName(personId: unknown, personType?: unknown): string {
	const tables = personType === "GTK" ? ["mod_employees", "mod_students"] : ["mod_students", "mod_employees", "core_persons"];
	const found = db.find(personId, tables);
	return found ? s(found.row.full_name) : "—";
}

const TITLES: Record<string, (row: Row) => string> = {
	mod_invoices: (r) => `${s(r.invoice_number)}${r.title ? ` · ${s(r.title)}` : ""}`,
	mod_journals: (r) => `${s(r.journal_number)} · ${s(r.description)}`,
	edu_schedules: (r) => {
		const a = r.assignment_id ? db.get("edu_teaching_assignments", r.assignment_id) : undefined;
		const grp = a?.group_label ? ` [${s(a.group_label)}]` : "";
		const wk = r.week_label ? ` (${s(r.week_label)})` : "";
		return `${s(r.subject)}${grp} · ${name("edu_study_groups", r.study_group_id)} · ${DAY_NAMES[Number(r.day_of_week) % 7]} ${minutesToClock(r.starts_minute)}${wk}`;
	},
	edu_teaching_assignments: (r) => `${name("edu_subjects", r.subject_id)} · ${name("edu_study_groups", r.study_group_id)}${r.group_label ? ` (${s(r.group_label)})` : ""} · ${name("mod_employees", r.employee_id)}`,
	edu_teaching_group_members: (r) => `${name("mod_students", r.student_id)} · ${name("edu_teaching_assignments", r.assignment_id)}`,
	edu_schedule_substitutions: (r) => `${name("edu_schedules", r.schedule_id)} → ${name("mod_employees", r.substitute_employee_id)}`,
	edu_study_group_memberships: (r) => `${name("mod_students", r.student_id)} · ${name("edu_study_groups", r.study_group_id)}`,
	grd_components: (r) => `${s(r.subject)} · ${s(r.name)} · ${name("edu_study_groups", r.study_group_id)}`,
	grd_scores: (r) => `${name("mod_students", r.student_id)} · ${s(r.score)}`,
	grd_remedial_logs: (r) => `Remedial ${s(r.previous_score)} → ${s(r.new_score)}`,
	rpt_cards: (r) => `Rapor ${name("mod_students", r.student_id)} · ${name("edu_academic_periods", r.period_id)}`,
	rpt_dispensations: (r) => `Dispensasi ${name("rpt_cards", r.card_id)}`,
	pt_krs_entries: (r) => `KRS ${name("mod_students", r.student_id)} · semester ${s(r.semester)}`,
	pt_mbkm_rpl_conversions: (r) => `${s(r.activity)} · ${name("mod_students", r.student_id)}`,
	pt_kkn_groups: (r) => `Kelompok ${s(r.village)}`,
	pt_kkn_daily_logs: (r) => `${dateId(r.log_date)} · ${s(r.activity)}`,
	pt_bap_logs: (r) => `BAP ${dateId(r.held_on)} · ${s(r.topic)}`,
	pt_yudisium_graduations: (r) => `Yudisium ${name("mod_students", r.student_id)}`,
	mod_attendance: (r) => `${holderName(r.person_id, r.person_type)} · ${dateId(r.attendance_date)}`,
	mod_wallets: (r) => `Dompet ${holderName(r.person_id, r.person_type)}`,
	mod_wallet_transactions: (r) => `${enumLabel(r.tx_type)} ${rupiah(r.amount_minor)}`,
	mod_wallet_mandates: (r) => `Mandat ${name("core_persons", r.guardian_person_id)} · ${name("mod_wallets", r.wallet_id)}`,
	mod_savings: (r) => s(r.name),
	mod_savings_withdrawals: (r) => `Penarikan ${rupiah(r.amount_minor)}`,
	mod_id_cards: (r) => `${s(r.holder_name)} · v${s(r.card_version)}`,
	mod_invoice_payments: (r) => `${enumLabel(r.channel)} ${rupiah(r.amount_minor)}`,
	mod_invoice_adjustments: (r) => `${enumLabel(r.kind)} · ${name("mod_invoices", r.invoice_id)}`,
	mod_invoice_ledgers: (r) => s(r.label),
	mod_journal_lines: (r) => `${name("mod_accounts", r.account_id)}`,
	mod_accounts: (r) => `${s(r.code)} ${s(r.name)}`,
	mod_payslips: (r) => `${name("mod_employees", r.employee_id)} · ${name("mod_payroll_runs", r.run_id)}`,
	mod_payroll_runs: (r) => `Gaji ${periodLabel(r.period)}`,
	mod_appraisals: (r) => `${name("mod_employees", r.employee_id)} · ${name("mod_appraisal_cycles", r.cycle_id)}`,
	mod_leave_requests: (r) => `${s(r.leave_type)} · ${name("mod_employees", r.employee_id)}`,
	mod_time_off_balances: (r) => `${s(r.leave_type)} ${s(r.period)} · ${name("mod_employees", r.employee_id)}`,
	mod_substitute_triggers: (r) => `Pengganti untuk ${name("mod_employees", r.employee_id)}`,
	mod_expense_claims: (r) => `Klaim ${rupiah(r.amount_minor)} · ${name("mod_employees", r.employee_id)}`,
	mod_employee_educations: (r) => `${s(r.level)} (${s(r.year_out)})`,
	mod_approval_requests: (r) => {
		if (r.title) return String(r.title);
		const category = db.get("mod_approval_categories", r.category_id);
		return String(category?.name ?? enumLabel(r.stage));
	},
	mod_approval_steps: (r) => `Langkah ${s(r.step_order)} · ${s(r.approver_role)}`,
	mod_asset_loans: (r) => `${name("mod_assets", r.asset_id)} · ${s(r.borrower)}`,
	mod_asset_tickets: (r) => `Tiket ${name("mod_assets", r.asset_id)}`,
	mod_inventory_stock: (r) => `Stok ${name("mod_inventory_items", r.item_id)}`,
	mod_pos_sale_items: (r) => `${s(r.item_name)} × ${s(r.quantity)}`,
	lib_book_copies: (r) => `${s(r.barcode)} · ${name("lib_catalog_books", r.book_id)}`,
	lib_circulations: (r) => `${name("lib_book_copies", r.copy_id)} · ${name("mod_students", r.student_id)}`,
	lib_ebook_read_logs: (r) => `${name("lib_ebooks", r.ebook_id)} · ${name("mod_students", r.student_id)}`,
	lms_enrollments: (r) => `${name("mod_students", r.student_id)} · ${name("lms_courses", r.course_id)}`,
	lms_submissions: (r) => `${name("mod_students", r.student_id)} · ${name("lms_assignments", r.assignment_id)}`,
	cbt_exam_sessions: (r) => `${name("cbt_exams", r.exam_id)} · ${name("edu_study_groups", r.study_group_id)}`,
	cbt_student_attempts: (r) => `${name("mod_students", r.student_id)} · ${name("cbt_exam_sessions", r.session_id)}`,
	cbt_attempt_answers: (r) => `Jawaban ${s(r.answer).slice(0, 40)}`,
	cbt_anti_cheat_events: (r) => `${s(r.event_type)} · ${s(r.detail)}`,
	cbt_proctor_reports: (r) => `Berita acara ${name("cbt_exam_sessions", r.session_id)}`,
	cbt_questions: (r) => s(r.prompt).slice(0, 80),
	bk_cases: (r) => `Kasus ${name("mod_students", r.student_id)}`,
	bk_sessions: (r) => `Sesi ${name("mod_students", r.student_id)}`,
	bk_case_access: (r) => `Akses ${name("core_users", r.user_id)}`,
	bk_home_visits: (r) => `Kunjungan ${name("mod_students", r.student_id)}`,
	bk_interest_assessments: (r) => `${s(r.instrument)} · ${name("mod_students", r.student_id)}`,
	bk_parent_summons: (r) => `${enumLabel(r.level)} · ${name("mod_students", r.student_id)}`,
	saf_discipline_points: (r) => `${s(r.category)} · ${name("mod_students", r.student_id)}`,
	saf_warning_letters: (r) => `${enumLabel(r.level)} · ${name("mod_students", r.student_id)}`,
	saf_evote_ballots: (r) => `Suara ${s(r.candidate_ref)}`,
	saf_evote_voter_roll: (r) => `${name("mod_students", r.student_id)}`,
	edu_dorm_placements: (r) => `${name("mod_students", r.student_id)} · ${name("edu_dormitories", r.dormitory_id)}`,
	edu_health_visits: (r) => `${name("mod_students", r.student_id)} · ${s(r.complaint)}`,
	edu_leave_permits: (r) => `Izin ${name("mod_students", r.student_id)}`,
	edu_tahfidz_logs: (r) => `${s(r.surah)} ${s(r.ayah_from)}–${s(r.ayah_to)} · ${name("mod_students", r.student_id)}`,
	ind_pkl_placements: (r) => `${name("mod_students", r.student_id)} · ${name("ind_partners_dudi", r.partner_id)}`,
	ind_pkl_daily_journals: (r) => `${dateId(r.journal_date)} · ${s(r.activity)}`,
	pddikti_sync_jobs: (r) => `${enumLabel(r.direction)} ${name("pddikti_sync_configs", r.config_id)} · ${dateId(r.created_at)}`,
	pddikti_sync_configs: (r) => `${s(r.entity)} (${enumLabel(r.feeder_mode)})`,
	pddikti_entity_mappings: (r) => `${s(r.entity)} ${s(r.local_uuid).slice(0, 8)}`,
	lppm_bkd_summaries: (r) => `BKD ${name("mod_employees", r.employee_id)} · ${s(r.period_label)}`,
	jrn_issues: (r) => `Vol. ${s(r.volume)} No. ${s(r.number)} (${s(r.year)})`,
	jrn_peer_reviews: (r) => `Review ${s(r.reviewer_ref)}`,
	repo_item_files: (r) => `${s(r.chapter)}`,
	qa_ami_findings: (r) => `${enumLabel(r.finding_type)} · ${s(r.description).slice(0, 60)}`,
	qa_ptk_actions: (r) => s(r.action).slice(0, 80),
	qa_rtm_minutes: (r) => `RTM ${dateId(r.held_on)}`,
	qa_spme_accreditations: (r) => `Akreditasi ${enumLabel(r.instrument)}`,
	qa_lkps_snapshots: (r) => `LKPS ${s(r.table_code)}`,
	cms_page_blocks: (r) => `Blok ${s(r.block_type)} #${s(r.position)}`,
	core_guardianships: (r) => `${name("core_persons", r.guardian_person_id)} → ${name("mod_students", r.student_id)}`,
	core_audit_logs: (r) => `${s(r.action)} · ${s(r.module_code)}`,
	core_users: (r) => s(r.display_name),
	core_notifications: (r) => s(r.title),
};

const FALLBACK_FIELDS = [
	"full_name",
	"holder_name",
	"display_name",
	"title",
	"name",
	"invoice_number",
	"journal_number",
	"sale_number",
	"letter_number",
	"registration_number",
	"asset_code",
	"sku",
	"code",
	"barcode",
	"period_label",
	"period",
	"label",
	"subject",
	"entity",
];

export function titleOf(table: string, row: Row | undefined): string {
	if (!row) return "—";
	const fn = TITLES[table];
	if (fn) return fn(row);
	for (const field of FALLBACK_FIELDS) {
		const value = row[field];
		if (value !== null && value !== undefined && value !== "") return String(value);
	}
	return row.id.slice(0, 8);
}

export function refLabel(table: string | undefined, id: unknown): string {
	if (!table || id === null || id === undefined || id === "") return "—";
	const row = db.get(table, id);
	return row ? titleOf(table, row) : "(tidak ditemukan)";
}
