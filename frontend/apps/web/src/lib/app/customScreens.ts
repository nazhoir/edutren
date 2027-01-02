// Screens that replace the generic table for a module view (`custom`) or add a panel
// under a record's details (`detailPanel`). Loaded lazily so the module shell stays small.
// A view whose key is missing here falls back to the generic list (see `fallbackView`).
import type { Component } from "svelte";
import type { Row } from "../shared/core/index";
import type { ViewConfig } from "../modules/types";

export interface CustomScreenProps {
	code: string;
	viewKey: string;
}

export interface DetailPanelProps {
	code: string;
	viewKey: string;
	row: Row;
	/** Call after the panel changed the record, so its details are read again. */
	onChange?: () => void;
}

type Loader<P extends Record<string, unknown>> = () => Promise<{
	default: Component<P>;
}>;

const smartScreen: Loader<CustomScreenProps & Record<string, unknown>> = () =>
	import("./screens/SmartModuleScreen.svelte");
const smartPanel: Loader<DetailPanelProps & Record<string, unknown>> = () =>
	import("./panels/SmartDetailPanel.svelte");

/** Screens made for entering or editing data; a view-only role gets the plain list instead. */
const ENTRY_SCREENS = new Set([
	"wallet/counter",
	"pos/cashier",
	"library/circulation",
	"website/cms",
	"id_cards/designer",
	"id_cards/print",
]);

export function isEntryScreen(key: string | undefined): boolean {
	return key !== undefined && ENTRY_SCREENS.has(key);
}

export const CUSTOM_SCREENS: Record<
	string,
	Loader<CustomScreenProps & Record<string, unknown>>
> = {
	// Dedicated custom editors & hero operational screens
	"letters/editor": () => import("../modules/governance/letters/LetterEditor.svelte"),
	"id_cards/designer": () => import("../modules/governance/id-cards/CardDesigner.svelte"),
	"id_cards/print": () => import("../modules/governance/id-cards/CardPrintSheet.svelte"),
	"website/cms": () => import("../modules/web/website/WebsiteCmsPanel.svelte"),
	"sign/documents": () => import("../modules/governance/screens/SignDocumentsScreen.svelte"),
	"approvals/inbox": () => import("../modules/governance/screens/ApprovalInbox.svelte"),
	"wallet/counter": () => import("../modules/finance/screens/WalletCounter.svelte"),
	"wallet/recap": () => import("../modules/finance/screens/WalletRecap.svelte"),
	"pos/cashier": () => import("../modules/operations/screens/PosCashier.svelte"),
	"pos/consignment": () => import("../modules/operations/screens/shop/ConsignmentDues.svelte"),
	"cbt/shared-banks": () => import("../modules/web/screens/SharedBanks.svelte"),
	"library/circulation": () => import("../modules/web/screens/LibraryCirculation.svelte"),
	"invoicing/billing-items": () => import("../modules/finance/screens/BillingItems.svelte"),
	"payments/gateway": () =>
		import("../modules/finance/screens/online/GatewayScreen.svelte"),
	"accounting/mappings": () =>
		import("../modules/finance/screens/journal/JournalAccounts.svelte"),

	"google_workspace/accounts": () =>
		import("../modules/services/google-workspace/AccountsScreen.svelte"),
	"google_workspace/requests": () =>
		import("../modules/services/google-workspace/RequestsScreen.svelte"),
	"google_workspace/groups": () =>
		import("../modules/services/google-workspace/GroupsScreen.svelte"),
	"google_workspace/institutions": () =>
		import("../modules/services/google-workspace/InstitutionsScreen.svelte"),
	"google_workspace/connection": () =>
		import("../modules/services/google-workspace/ConnectionScreen.svelte"),

	// Board / pipeline views
	"courses/board": smartScreen,
	"recruitment/pipeline": smartScreen,
	"journal/board": smartScreen,

	// Summary / report / dashboard views
	"courses/competency": smartScreen,
	"academic/khs": smartScreen,
	"attendance/recap": smartScreen,
	"counseling/dashboard": smartScreen,
	"counseling/report": smartScreen,
	"boarding/occupancy": smartScreen,
	"boarding/tahfidz": smartScreen,
	"accounting/reports": smartScreen,
	"pddikti/dashboard": smartScreen,
	"lppm/bkd": smartScreen,
	"inventory/stock": smartScreen,
	"pos/report": smartScreen,

	// Calendar / agenda views
	"academic/calendar": smartScreen,
	"academic/timetable": () =>
		import("../modules/education/screens/timetable/TimetableScreen.svelte"),
	"time_off/calendar": smartScreen,

	// Operational / workspace views
	"students/transfer": smartScreen,
	"students/advisors": () =>
		import("../modules/education/screens/AdvisorsScreen.svelte"),
	"academic/setup": () => import("../modules/education/screens/AcademicSetup.svelte"),
	"academic/subject-catalog": () => import("../modules/education/screens/SubjectCatalog.svelte"),
	"academic/workload": smartScreen,
	"academic/grade-rules": () =>
		import("../modules/education/screens/GradeRules.svelte"),
	"academic/assessment": smartScreen,
	"academic/gradebook": smartScreen,
	"academic/report-periods": smartScreen,
	"boarding/prayer": smartScreen,
	"employees/multi-unit": smartScreen,
	"pos/stock": smartScreen,
};

export const DETAIL_PANELS: Record<
	string,
	Loader<DetailPanelProps & Record<string, unknown>>
> = {
	// Dedicated hero detail panels
	"academic/score-sheet": () =>
		import("../modules/education/panels/ScoreSheetPanel.svelte"),
	"academic/report-card": () =>
		import("../modules/education/report-cards/ReportCardPanel.svelte"),
	"letters/preview": () => import("../modules/governance/letters/LetterPrintPanel.svelte"),
	"id_cards/preview": () => import("../modules/governance/id-cards/CardPreviewPanel.svelte"),
	"website/site-manager": () => import("../modules/web/website/WebsiteCmsPanel.svelte"),
	"website/page-builder": () => import("../modules/web/website/PageBuilderPanel.svelte"),
	"sign/verification": () => import("../modules/governance/panels/SignVerificationPanel.svelte"),
	"evote/results": () => import("../modules/evote/panels/EvoteResultsPanel.svelte"),
	"boarding/permit-qr": () => import("../modules/education/panels/PermitQrPanel.svelte"),
	"payroll/payslip": () => import("../modules/hr/panels/PayslipPanel.svelte"),

	// Spec-driven detail panels
	"teaching_modules/preview": smartPanel,
	"approvals/steps": smartPanel,
	"letters/template-preview": smartPanel,
	"pddikti/job-errors": smartPanel,
	"qa/lkps": smartPanel,
	"payroll/run-summary": smartPanel,
	"assets/depreciation": smartPanel,
	"cbt/question-preview": smartPanel,
	"cbt/attempt-grading": () => import("../modules/web/panels/AttemptGradingPanel.svelte"),
};

/**
 * Components between the title and the list of a view (`intro`). `rows` is replaced whenever the
 * list is read again, so the component can follow.
 */
export const INTROS: Record<string, Loader<{ rows: Row[] }>> = {
	"students/admission-page": () =>
		import("../modules/education/screens/AdmissionPage.svelte"),
	"payments/gateway-status": () =>
		import("../modules/finance/screens/transfers/GatewayStatus.svelte"),
};

export interface SheetProps {
	onClose: () => void;
	onDone: (message: string) => void;
}

/** Dialogs that fill a whole class at once (`sheet` on a view). */
export const SHEETS: Record<
	string,
	Loader<SheetProps & Record<string, unknown>>
> = {
	"academic/cocurricular": () =>
		import("../modules/education/screens/marks/CocurricularSheet.svelte"),
	"academic/extracurricular": () =>
		import("../modules/education/screens/marks/ExtracurricularSheet.svelte"),
	"academic/publish-report-cards": () =>
		import("../modules/education/report-cards/PublishCardsDialog.svelte"),
};

export function customScreen(key: string | undefined) {
	return key ? CUSTOM_SCREENS[key] : undefined;
}

export function detailPanel(key: string | undefined) {
	return key ? DETAIL_PANELS[key] : undefined;
}

/**
 * Custom screens that summarise data (reports, recaps, dashboards, ledgers). Their
 * view stays read-only: adding or editing the raw rows there would not match what the
 * screen is for, and the entry screen of the same table already offers the forms.
 */
export const SUMMARY_SCREENS: ReadonlySet<string> = new Set([
	"academic/khs",
	"academic/setup",
	"accounting/reports",
	"attendance/recap",
	"boarding/occupancy",
	"boarding/tahfidz",
	"counseling/dashboard",
	"counseling/report",
	"courses/competency",
	"inventory/stock",
	"lppm/bkd",
	"pddikti/dashboard",
	"pos/report",
	"wallet/recap",
]);

/** True when the screen only summarises data (see `SUMMARY_SCREENS`). */
export function isSummaryScreen(
	view: Pick<ViewConfig, "custom" | "readonly">,
): boolean {
	return Boolean(
		view.readonly || (view.custom && SUMMARY_SCREENS.has(view.custom)),
	);
}

/**
 * The generic list shown for a custom view whose screen delegates back to table CRUD.
 *
 * It takes the columns, form, and write rules of `twin`, the regular view of the same
 * table, and keeps the custom view's own name, menu place, and visibility. Create, edit,
 * and delete then follow the same role permissions and endpoint checks as the regular
 * view. The twin's own create route and button text are not taken. Summary screens stay
 * read-only.
 */
export function fallbackView(
	custom: ViewConfig,
	twin: ViewConfig | undefined,
): ViewConfig {
	const base = twin ?? custom;
	return {
		...base,
		key: custom.key,
		module: custom.module ?? base.module,
		dataModule: custom.dataModule ?? base.dataModule,
		label: custom.label,
		singular: custom.singular || base.singular,
		description: custom.description ?? base.description,
		icon: custom.icon ?? base.icon,
		group: custom.group ?? base.group,
		units: custom.units ?? base.units,
		scopes: custom.scopes ?? base.scopes,
		read: custom.read ?? base.read,
		// The twin's create route and button text belong to the twin screen (for
		// example employee onboarding); the fallback adds through its own form.
		createPath: custom.createPath,
		createLabel: custom.createLabel,
		hidden: custom.hidden,
		custom: undefined,
		readonly: isSummaryScreen(custom) || Boolean(base.readonly),
	};
}
