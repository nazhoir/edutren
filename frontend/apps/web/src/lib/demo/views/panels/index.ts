// Panel tambahan di halaman detail (tab kedua), dipilih lewat ViewConfig.detailPanel.
import type { Component } from "svelte";
import type { Row } from "../../core/types";
import type { RegisteredModule } from "../../modules/registry";
import type { ViewConfig } from "../../modules/types";
import ApprovalSteps from "./ApprovalSteps.svelte";
import CardPreview from "./CardPreview.svelte";
import Depreciation from "./Depreciation.svelte";
import ElectionPanel from "./ElectionPanel.svelte";
import GroupSummary from "./GroupSummary.svelte";
import JobErrors from "./JobErrors.svelte";
import JournalLines from "./JournalLines.svelte";
import LetterPreview from "./LetterPreview.svelte";
import Lkps from "./Lkps.svelte";
import PageBuilder from "./PageBuilder.svelte";
import Payslip from "./Payslip.svelte";
import PermitQr from "./PermitQr.svelte";
import Proctor from "./Proctor.svelte";
import QuestionPreview from "./QuestionPreview.svelte";
import ReportCard from "./ReportCard.svelte";
import RevisionPanels from "./RevisionPanels.svelte";
import RunSummary from "./RunSummary.svelte";
import SignVerification from "./SignVerification.svelte";
import StudentSummary from "./StudentSummary.svelte";
import TeachingModulePreview from "./TeachingModulePreview.svelte";

export interface PanelProps {
	row: Row;
	view: ViewConfig;
	module: RegisteredModule;
}

export interface PanelDef {
	label: string;
	component: Component<PanelProps>;
}

export const PANELS: Record<string, PanelDef> = {
	"accounting/journal-lines": { label: "Baris & keseimbangan", component: JournalLines },
	"assets/depreciation": { label: "Penyusutan & label", component: Depreciation },
	"payroll/run-summary": { label: "Ringkasan periode", component: RunSummary },
	"payroll/payslip": { label: "Dokumen slip", component: Payslip },
	"approvals/steps": { label: "Langkah & data asal", component: ApprovalSteps },
	"id_cards/preview": { label: "Pratinjau kartu", component: CardPreview },
	"letters/preview": { label: "Pratinjau surat", component: LetterPreview },
	"sign/verification": { label: "Verifikasi & QR", component: SignVerification },
	"website/page-builder": { label: "Penyusun halaman", component: PageBuilder },
	"cbt/question-preview": { label: "Pratinjau soal", component: QuestionPreview },
	"cbt/proctor": { label: "Pengawasan langsung", component: Proctor },
	"students/summary": { label: "Profil 360°", component: StudentSummary },
	"academic/report-card": { label: "Dokumen rapor", component: ReportCard },
	"academic/group-summary": { label: "Ringkasan rombel", component: GroupSummary },
	"boarding/permit-qr": { label: "Kartu izin (QR)", component: PermitQr },
	"student_affairs/results": { label: "Hasil & partisipasi", component: ElectionPanel },
	"teaching_modules/preview": { label: "Pratinjau modul", component: TeachingModulePreview },
	"pddikti/job-errors": { label: "Galat & muatan", component: JobErrors },
	"qa/lkps": { label: "Tabel LKPS", component: Lkps },
	"courses/batch": { label: "Progres & kompetensi", component: RevisionPanels },
	"courses/session-attendance": { label: "Presensi sesi", component: RevisionPanels },
	"courses/certificate": { label: "Pratinjau sertifikat", component: RevisionPanels },
	"employees/assignments": { label: "Penugasan lintas lembaga", component: RevisionPanels },
	"letters/template-preview": { label: "Pratinjau templat", component: RevisionPanels },
};
