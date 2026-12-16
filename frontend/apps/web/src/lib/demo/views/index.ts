// Tampilan kustom pengganti daftar generik (kasir, buku nilai, jadwal, kanban, dst.).
import type { Component } from "svelte";
import type { RegisteredModule } from "../modules/registry";
import type { ViewConfig } from "../modules/types";
import Timetable from "./academic/Timetable.svelte";
import Gradebook from "./academic/Gradebook.svelte";
import Assessment from "./academic/Assessment.svelte";
import AcademicCalendar from "./academic/Calendar.svelte";
import GradingPolicy from "./academic/GradingPolicy.svelte";
import Khs from "./academic/Khs.svelte";
import Promotion from "./academic/Promotion.svelte";
import ReportPeriods from "./academic/ReportPeriods.svelte";
import AcademicSetup from "./academic/Setup.svelte";
import Workload from "./academic/Workload.svelte";
import Prayer from "./boarding/Prayer.svelte";
import Tahfidz from "./boarding/Tahfidz.svelte";
import CounselingDashboard from "./counseling/Dashboard.svelte";
import CounselingReport from "./counseling/Report.svelte";
import CourseBoard from "./courses/Board.svelte";
import Competency from "./courses/Competency.svelte";
import MultiUnit from "./employees/MultiUnit.svelte";
import LetterEditor from "./letters/Editor.svelte";
import StoreReport from "./pos/Report.svelte";
import StoreStock from "./pos/Stock.svelte";
import StudentTransfer from "./students/Transfer.svelte";
import Reports from "./accounting/Reports.svelte";
import Inbox from "./approvals/Inbox.svelte";
import Recap from "./attendance/Recap.svelte";
import Occupancy from "./boarding/Occupancy.svelte";
import Designer from "./id_cards/Designer.svelte";
import PrintCards from "./id_cards/Print.svelte";
import Stock from "./inventory/Stock.svelte";
import BulkBilling from "./invoicing/BulkBilling.svelte";
import Board from "./journal/Board.svelte";
import Circulation from "./library/Circulation.svelte";
import Bkd from "./lppm/Bkd.svelte";
import PddiktiDashboard from "./pddikti/Dashboard.svelte";
import Cashier from "./pos/Cashier.svelte";
import Pipeline from "./recruitment/Pipeline.svelte";
import Ai from "./teaching_modules/Ai.svelte";
import LeaveCalendar from "./time_off/Calendar.svelte";
import Counter from "./wallet/Counter.svelte";

export interface CustomViewProps {
	module: RegisteredModule;
	view: ViewConfig;
}

export const CUSTOM_VIEWS: Record<string, Component<CustomViewProps>> = {
	"invoicing/bulk-billing": BulkBilling,
	"accounting/reports": Reports,
	"wallet/counter": Counter,
	"inventory/stock": Stock,
	"pos/cashier": Cashier,
	"recruitment/pipeline": Pipeline,
	"time_off/calendar": LeaveCalendar,
	"approvals/inbox": Inbox,
	"id_cards/designer": Designer,
	"id_cards/print": PrintCards,
	"library/circulation": Circulation,
	"academic/timetable": Timetable,
	"academic/gradebook": Gradebook,
	"attendance/recap": Recap,
	"boarding/occupancy": Occupancy,
	"teaching_modules/ai": Ai,
	"pddikti/dashboard": PddiktiDashboard,
	"lppm/bkd": Bkd,
	"journal/board": Board,
	"academic/setup": AcademicSetup,
	"academic/workload": Workload,
	"academic/calendar": AcademicCalendar,
	"academic/grading-policy": GradingPolicy,
	"academic/assessment": Assessment,
	"academic/promotion": Promotion,
	"academic/report-periods": ReportPeriods,
	"academic/khs": Khs,
	"students/transfer": StudentTransfer,
	"counseling/dashboard": CounselingDashboard,
	"counseling/report": CounselingReport,
	"boarding/tahfidz": Tahfidz,
	"boarding/prayer": Prayer,
	"courses/board": CourseBoard,
	"courses/competency": Competency,
	"pos/stock": StoreStock,
	"pos/report": StoreReport,
	"letters/editor": LetterEditor,
	"employees/multi-unit": MultiUnit,
};
