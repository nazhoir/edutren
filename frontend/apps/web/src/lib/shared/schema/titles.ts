// Judul tampilan per baris dan label rujukan FK.

import { dateId, minutesToClock, periodLabel, rupiah } from "../core/format";
import { DAY_NAMES, enumLabel } from "../core/labels";
import type { Row } from "../core/types";

const s = (v: unknown): string =>
	v === null || v === undefined ? "" : String(v);

/** Name of a related row, or null while it is unknown. */
export type RelationName = (table: string, id: unknown) => string | null;

type Title = (row: Row, name: (table: string, id: unknown) => string) => string;

const TITLES: Record<string, Title> = {
	mod_invoices: (r) =>
		`${s(r.invoice_number)}${r.title ? ` · ${s(r.title)}` : ""}`,
	mod_journals: (r) => `${s(r.journal_number)} · ${s(r.description)}`,
	edu_schedules: (r, name) => {
		const wk = r.week_label ? ` (${s(r.week_label)})` : "";
		return `${s(r.subject)} · ${name("edu_study_groups", r.study_group_id)} · ${DAY_NAMES[Number(r.day_of_week) % 7]} ${minutesToClock(r.starts_minute)}${wk}`;
	},
	edu_teaching_assignments: (r, name) =>
		`${name("edu_subjects", r.subject_id)} · ${name("edu_study_groups", r.study_group_id)}${r.group_label ? ` (${s(r.group_label)})` : ""} · ${name("mod_employees", r.employee_id)}`,
	edu_teaching_group_members: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("edu_teaching_assignments", r.assignment_id)}`,
	edu_schedule_substitutions: (r, name) =>
		`${name("edu_schedules", r.schedule_id)} → ${name("mod_employees", r.substitute_employee_id)}`,
	edu_study_group_memberships: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("edu_study_groups", r.study_group_id)}`,
	grd_components: (r, name) =>
		`${s(r.subject)} · ${s(r.name)} · ${name("edu_study_groups", r.study_group_id)}`,
	grd_scores: (r, name) =>
		`${name("mod_students", r.student_id)} · ${s(r.score)}`,
	grd_remedial_logs: (r) =>
		`Remedial ${s(r.previous_score)} → ${s(r.new_score)}`,
	rpt_cards: (r, name) =>
		`Rapor ${name("mod_students", r.student_id)} · ${name("edu_academic_periods", r.period_id)}`,
	rpt_dispensations: (r, name) => `Dispensasi ${name("rpt_cards", r.card_id)}`,
	pt_krs_entries: (r, name) =>
		`KRS ${name("mod_students", r.student_id)} · semester ${s(r.semester)}`,
	pt_mbkm_rpl_conversions: (r, name) =>
		`${s(r.activity)} · ${name("mod_students", r.student_id)}`,
	pt_kkn_groups: (r) => `Kelompok ${s(r.village)}`,
	pt_kkn_daily_logs: (r) => `${dateId(r.log_date)} · ${s(r.activity)}`,
	pt_class_offerings: (r, name) =>
		`${name("pt_courses", r.course_id)} · ${s(r.class_code)}`,
	pt_prior_courses: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("pt_courses", r.course_id)}`,
	pt_krs_items: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("pt_class_offerings", r.offering_id)}`,
	pt_grades: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("pt_courses", r.course_id)}`,
	crs_enrollments: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("crs_batches", r.batch_id)}`,
	crs_sessions: (r) => `Sesi ${s(r.session_no)} · ${s(r.topic)}`,
	crs_placements: (r, name) =>
		`${name("mod_students", r.student_id)} · ${s(r.company_name)}`,
	crs_ratings: (r, name) => `Penilaian ${name("mod_students", r.student_id)}`,
	pos_shifts: (r, name) =>
		`Shift ${name("pos_outlets", r.outlet_id)} · ${dateId(r.opened_at)}`,
	pos_stock_moves: (r, name) =>
		`${enumLabel(r.kind)} · ${name("pos_products", r.product_id)}`,
	pos_consignment_payouts: (r) => s(r.payout_number),
	pos_consignment_dues: (r) => `${s(r.product_name)} × ${s(r.quantity)}`,
	mod_payment_accounts: (r) =>
		`${s(r.bank_name)} ${s(r.account_number)}`,
	mod_payment_confirmations: (r) =>
		`Transfer ${rupiah(r.amount_minor)} dari ${s(r.sender_name)}`,
	mod_payment_gateways: (r) => enumLabel(r.provider),
	mod_invoice_payment_charges: (r) =>
		`${enumLabel(r.method ?? r.channel)} ${rupiah(r.amount_minor)}`,
	pt_bap_logs: (r) => `BAP ${dateId(r.held_on)} · ${s(r.topic)}`,
	pt_yudisium_graduations: (r, name) =>
		`Yudisium ${name("mod_students", r.student_id)}`,
	mod_attendance: (r, name) =>
		`${name(r.person_type === "GTK" ? "mod_employees" : "mod_students", r.person_id)} · ${dateId(r.attendance_date)}`,
	mod_wallets: (r, name) =>
		`Dompet ${s(r.person_name) || name("core_persons", r.person_id)}`,
	mod_wallet_transactions: (r) =>
		`${enumLabel(r.tx_type)} ${rupiah(r.amount_minor)}`,
	mod_wallet_mandates: (r, name) =>
		`Mandat ${name("core_persons", r.guardian_person_id)} · ${name("mod_wallets", r.wallet_id)}`,
	mod_savings: (r) => s(r.name),
	mod_savings_withdrawals: (r) => `Penarikan ${rupiah(r.amount_minor)}`,
	mod_id_cards: (r) => `${s(r.holder_name)} · v${s(r.card_version)}`,
	mod_invoice_payments: (r) =>
		`${enumLabel(r.channel)} ${rupiah(r.amount_minor)}`,
	mod_invoice_adjustments: (r, name) =>
		`${enumLabel(r.kind)} · ${name("mod_invoices", r.invoice_id)}`,
	mod_invoice_ledgers: (r) => s(r.label),
	mod_journal_lines: (r, name) => `${name("mod_accounts", r.account_id)}`,
	mod_accounts: (r) => `${s(r.code)} ${s(r.name)}`,
	mod_payroll_rate_configs: (r) => `Tarif mulai ${dateId(r.effective_from)}`,
	mod_payslips: (r, name) =>
		`${name("mod_employees", r.employee_id)} · ${name("mod_payroll_runs", r.run_id)}`,
	mod_payroll_runs: (r) => `Gaji ${periodLabel(r.period)}`,
	mod_appraisals: (r, name) =>
		`${name("mod_employees", r.employee_id)} · ${name("mod_appraisal_cycles", r.cycle_id)}`,
	mod_leave_requests: (r, name) =>
		`${s(r.leave_type)} · ${name("mod_employees", r.employee_id)}`,
	mod_time_off_balances: (r, name) =>
		`${s(r.leave_type)} ${s(r.period)} · ${name("mod_employees", r.employee_id)}`,
	mod_substitute_triggers: (r, name) =>
		`Pengganti untuk ${name("mod_employees", r.employee_id)}`,
	mod_expense_claims: (r, name) =>
		`Klaim ${rupiah(r.amount_minor)} · ${name("mod_employees", r.employee_id)}`,
	mod_employee_educations: (r) => `${s(r.level)} (${s(r.year_out)})`,
	mod_approval_requests: (r, name) =>
		s(r.title) ||
		(r.category_id
			? name("mod_approval_categories", r.category_id)
			: enumLabel(r.stage)),
	mod_approval_steps: (r) =>
		`Langkah ${s(r.step_order)} · ${s(r.approver_role)}`,
	mod_asset_loans: (r, name) =>
		`${name("mod_assets", r.asset_id)} · ${s(r.borrower)}`,
	mod_asset_tickets: (r, name) => `Tiket ${name("mod_assets", r.asset_id)}`,
	mod_inventory_stock: (r, name) =>
		`Stok ${name("mod_inventory_items", r.item_id)}`,
	mod_pos_sale_items: (r) => `${s(r.item_name)} × ${s(r.quantity)}`,
	lib_book_copies: (r, name) =>
		`${s(r.barcode)} · ${name("lib_catalog_books", r.book_id)}`,
	lib_circulations: (r, name) =>
		`${name("lib_book_copies", r.copy_id)} · ${name("mod_students", r.student_id)}`,
	lib_ebook_read_logs: (r, name) =>
		`${name("lib_ebooks", r.ebook_id)} · ${name("mod_students", r.student_id)}`,
	lms_enrollments: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("lms_courses", r.course_id)}`,
	lms_submissions: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("lms_assignments", r.assignment_id)}`,
	cbt_exam_sessions: (r, name) =>
		`${name("cbt_exams", r.exam_id)} · ${name("edu_study_groups", r.study_group_id)}`,
	cbt_student_attempts: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("cbt_exam_sessions", r.session_id)}`,
	cbt_attempt_answers: (r) => `Jawaban ${s(r.answer).slice(0, 40)}`,
	cbt_anti_cheat_events: (r) => `${s(r.event_type)} · ${s(r.detail)}`,
	cbt_proctor_reports: (r, name) =>
		`Berita acara ${name("cbt_exam_sessions", r.session_id)}`,
	cbt_questions: (r) => s(r.prompt).slice(0, 80),
	bk_cases: (r, name) => `Kasus ${name("mod_students", r.student_id)}`,
	bk_sessions: (r, name) => `Sesi ${name("mod_students", r.student_id)}`,
	bk_case_access: (r, name) => `Akses ${name("core_users", r.user_id)}`,
	bk_home_visits: (r, name) =>
		`Kunjungan ${name("mod_students", r.student_id)}`,
	bk_interest_assessments: (r, name) =>
		`${s(r.instrument)} · ${name("mod_students", r.student_id)}`,
	bk_parent_summons: (r, name) =>
		`${enumLabel(r.level)} · ${name("mod_students", r.student_id)}`,
	saf_discipline_points: (r, name) =>
		`${s(r.category)} · ${name("mod_students", r.student_id)}`,
	saf_warning_letters: (r, name) =>
		`${enumLabel(r.level)} · ${name("mod_students", r.student_id)}`,
	saf_evote_ballots: (r) => `Suara ${s(r.candidate_ref)}`,
	saf_evote_voter_roll: (r, name) => `${name("mod_students", r.student_id)}`,
	edu_dorm_placements: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("edu_dormitories", r.dormitory_id)}`,
	edu_health_visits: (r, name) =>
		`${name("mod_students", r.student_id)} · ${s(r.complaint)}`,
	edu_leave_permits: (r, name) => `Izin ${name("mod_students", r.student_id)}`,
	edu_tahfidz_logs: (r, name) =>
		`${s(r.surah)} ${s(r.ayah_from)}–${s(r.ayah_to)} · ${name("mod_students", r.student_id)}`,
	ind_pkl_placements: (r, name) =>
		`${name("mod_students", r.student_id)} · ${name("ind_partners_dudi", r.partner_id)}`,
	ind_pkl_daily_journals: (r) => `${dateId(r.journal_date)} · ${s(r.activity)}`,
	pddikti_sync_jobs: (r, name) =>
		`${enumLabel(r.direction)} ${name("pddikti_sync_configs", r.config_id)} · ${dateId(r.created_at)}`,
	pddikti_sync_configs: (r) => `${s(r.entity)} (${enumLabel(r.feeder_mode)})`,
	pddikti_entity_mappings: (r) =>
		`${s(r.entity)} ${s(r.local_uuid).slice(0, 8)}`,
	lppm_bkd_summaries: (r, name) =>
		`BKD ${name("mod_employees", r.employee_id)} · ${s(r.period_label)}`,
	jrn_issues: (r) => `Vol. ${s(r.volume)} No. ${s(r.number)} (${s(r.year)})`,
	jrn_peer_reviews: (r) => `Review ${s(r.reviewer_ref)}`,
	repo_item_files: (r) => `${s(r.chapter)}`,
	qa_ami_findings: (r) =>
		`${enumLabel(r.finding_type)} · ${s(r.description).slice(0, 60)}`,
	qa_ptk_actions: (r) => s(r.action).slice(0, 80),
	qa_rtm_minutes: (r) => `RTM ${dateId(r.held_on)}`,
	qa_spme_accreditations: (r) => `Akreditasi ${enumLabel(r.instrument)}`,
	qa_lkps_snapshots: (r) => `LKPS ${s(r.table_code)}`,
	cms_page_blocks: (r) => `Blok ${s(r.block_type)} #${s(r.position)}`,
	core_guardianships: (r, name) =>
		`${name("core_persons", r.guardian_person_id)} → ${name("mod_students", r.student_id)}`,
	core_audit_logs: (r) => `${s(r.action)} · ${s(r.module_code)}`,
	core_users: (r) => s(r.display_name),
	core_notifications: (r) => s(r.title),
	ins_schedules: (r, name) =>
		`${name("ins_plans", r.plan_id)} · angsuran ke-${s(r.seq)}`,
	kop_loans: (r, name) =>
		`${name("kop_members", r.member_id)} · pinjaman ${rupiah(r.principal_minor)}`,
	kop_savings: (r, name) =>
		`${name("kop_members", r.member_id)} · ${enumLabel(r.saving_kind, "kop_savings.saving_kind")} ${dateId(r.recorded_on)}`,
	zis_receipts: (r, name) =>
		`${s(r.donor_name)} · ${name("zis_programs", r.program_id)}`,
	zis_distributions: (r, name) =>
		`${s(r.recipient_name)} · ${name("zis_programs", r.program_id)}`,
	trn_passengers: (r) =>
		[s(r.passenger_name), s(r.stop_name)].filter(Boolean).join(" · "),
	trn_boardings: (r, name) =>
		`${name("trn_passengers", r.passenger_id)} · ${dateId(r.boarded_at)}`,
	fo_visitors: (r) =>
		[s(r.visitor_name), s(r.organization)].filter(Boolean).join(" · "),
	gst_bookings: (r, name) =>
		`${s(r.guest_name)} · ${name("gst_rooms", r.room_id)} · ${dateId(r.check_in)}`,
	pos_purchase_items: (r, name) => name("pos_products", r.product_id),
	shp_order_items: (r, name) => name("shp_products", r.product_id),
	ltr_dispositions: (r, name) =>
		`Disposisi ${name("ltr_incoming", r.incoming_id)} · ${name("mod_employees", r.to_employee_id)}`,
	pst_room_inspections: (r, name) =>
		`${name("edu_dormitories", r.dormitory_id)}${r.room ? ` kamar ${s(r.room)}` : ""} · ${dateId(r.inspected_on)}`,
	bk_classical_services: (r) => `${s(r.topic)} · ${dateId(r.held_on)}`,
	crs_assessments: (r, name) =>
		`${name("crs_enrollments", r.enrollment_id)} · ${name("crs_competency_units", r.unit_id)}`,
	obe_course_maps: (r, name) =>
		`${s(r.course_code)} · ${name("obe_outcomes", r.outcome_id)}`,
	oapi_deliveries: (r) => `${s(r.event)} · ${dateId(r.created_at)}`,
	wa_templates: (r) => enumLabel(r.event),
	grd_assessment_rules: (r) => enumLabel(r.kind),
	mod_journal_account_mappings: (r, name) =>
		`${enumLabel(r.mapping_key)} · ${name("mod_accounts", r.account_id)}`,
	gws_connections: (r) => s(r.admin_email),
	gws_shares: (r) => s(r.domain),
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
	"order_no",
	"purchase_number",
	"certificate_number",
	"sku",
	"code",
	"barcode",
	"period_label",
	"period",
	"label",
	"subject",
	"entity",
];

/** Title of a row; related rows are named by `relation` and fall back to a short id. */
export function titleOf(
	table: string,
	row: Row | undefined,
	relation: RelationName = () => null,
): string {
	if (!row) return "—";
	const fn = TITLES[table];
	if (fn)
		return fn(row, (of, id) =>
			id ? (relation(of, id) ?? String(id).slice(0, 8)) : "—",
		);
	for (const field of FALLBACK_FIELDS) {
		const value = row[field];
		if (value !== null && value !== undefined && value !== "")
			return String(value);
	}
	// A record about one person carries that person's name when it has none of its own.
	const person =
		relation("mod_students", row.student_id) ??
		relation("mod_employees", row.employee_id);
	return person ?? row.id.slice(0, 8);
}
