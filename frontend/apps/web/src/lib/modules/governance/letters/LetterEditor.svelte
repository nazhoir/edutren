<script lang="ts">
// Letter Builder 3-pane desktop-first studio with mobile tab fallback.
// Left: Kop, Variabel, Penandatangan, QR, Templat, Aset, Riwayat
// Center: Toolbar (Undo/Redo, Autosave, Save, Status, Sign, PDF, DOCX, Print) + Rich Text + Live Preview
// Right: Contextual Inspector (Metadata, Kertas/Margin/Font/Header/Footer, Penandatangan, QR)
import { onDestroy, onMount, tick } from "svelte";
import { session } from "#lib";
import { beforeNavigate, goto, replaceState } from "$app/navigation";
import { page } from "$app/state";
import { viewHref } from "../../../app/viewSlugs";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import {
	defaultProfile,
	FONTS,
	type FontKey,
	MAX_HEADER_IMAGE_BYTES,
	MAX_LOGO_BYTES,
	normalizeProfile,
	PAPERS,
	type PaperCode,
	type PrintProfile,
	resolveLayout,
} from "../../../print/profile";
import {
	looksLikeHtml,
	MERGE_FIELDS,
	plainTextToHtml,
	sanitizeLetterHtml,
} from "../../../print/sanitize";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, Icon, StatusBadge } from "../../../shared/ui/index";
import { dateTimeShortId, isoDate } from "../../../shared/core/format";
import LetterDocument from "./LetterDocument.svelte";
import {
	ASSET_KIND_LABELS,
	categoryLabel,
	defaultDesign,
	defaultQrConfig,
	isBlankSigner,
	LETTER_CATEGORIES,
	LETTER_STATUS_LABELS,
	LETTERHEAD_MODE_LABELS,
	type LetterAssetRecord,
	type LetterDesign,
	type LetterheadRecord,
	type LetterQrConfig,
	type LetterRecord,
	type LetterRevisionRecord,
	type LetterTemplateRecord,
	newSignerBlock,
	normalizeSigners,
	OPENING_PHRASE_PRESETS,
	parseRecipients,
	type SignerBlock,
	type SignerProfileRecord,
	type SignerStatusRecord,
	tidyDesign,
	tidyQr,
	tidySigner,
} from "./LetterStudioTypes";

interface RefUser {
	id: string;
	label: string;
	hint?: string | null;
}

const { code = "letters" }: { code?: string; viewKey?: string; portal?: boolean } = $props();

const roleCan = (needed: string) =>
	session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes(needed);
const canWrite = $derived(
	!session.viewOnly("letters") && (roleCan("LETTER_PROCESS") || roleCan("HR_WRITE")),
);
const canApprove = $derived(roleCan("APPROVE"));

// Studio data from DB
let baseProfile = $state<PrintProfile>(defaultProfile());
let templates = $state<LetterTemplateRecord[]>([]);
let letterheads = $state<LetterheadRecord[]>([]);
let signerProfiles = $state<SignerProfileRecord[]>([]);
let workspaceUsers = $state<RefUser[]>([]);
let signersStatus = $state<SignerStatusRecord[]>([]);
let assets = $state<LetterAssetRecord[]>([]);
let revisions = $state<LetterRevisionRecord[]>([]);

// UI state
let loading = $state(true);
let saving = $state(false);
let autosaving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let leftTab = $state<"kop" | "variabel" | "ttd" | "qr" | "templat" | "aset" | "riwayat">("templat");
let inspectorTab = $state<"dokumen" | "halaman" | "ttd" | "qr">("dokumen");
let mobilePane = $state<"panel" | "editor" | "preview">("editor");
let viewMode = $state<"split" | "edit" | "preview">("split");
let showLeftPanel = $state(true);
let showRightPanel = $state(true);
let zoom = $state(1);
let activeSignerIdx = $state(0);
let lastSavedAt = $state<string>("");

// Letter state
let letterId = $state<string | null>(null);
let letterNumber = $state("");
let manualNumber = $state(false);
let unitCode = $state("");
let status = $state("DRAFT");
let versionNo = $state(1);
let verificationToken = $state<string | null>(null);
let signDocumentId = $state<string | null>(null);
let templateId = $state("");
let letterheadId = $state("");
let category = $state("UNDANGAN");
let title = $state("");
let recipient = $state("");
let recipientRole = $state("");
let recipientAddress = $state("");
let attachment = $state("");
let classification = $state("");
let letterDate = $state(isoDate(new Date()));
let headerText = $state("");
let footerText = $state("");
let body = $state("");
let design = $state<LetterDesign>(defaultDesign());
let signers = $state<SignerBlock[]>([newSignerBlock("Kepala Lembaga", "")]);
let qrConfig = $state<LetterQrConfig>(defaultQrConfig());
let editor = $state<HTMLDivElement | null>(null);

// Undo / redo history stack (lightweight snapshots)
let undoStack = $state<string[]>([]);
let redoStack = $state<string[]>([]);
let lastSnapshot = $state("");
/** What the server holds; anything else on screen is unsaved. */
let savedSnapshot = $state("");
let autosaveFailed = $state(false);
let autosaveTimer: ReturnType<typeof setTimeout> | null = null;

// Dialogs
let templateDialog = $state(false);
let tplName = $state("");
let tplDesc = $state("");
let tplSignerRole = $state("");
let tplRequestable = $state(false);
let tplFavorite = $state(false);
let tplDefault = $state(false);
let tplError = $state("");
let cancelDialog = $state(false);
let cancelReason = $state("");
let declineDialog = $state(false);
let declineTargetId = $state<string | null>(null);
let declineNote = $state("");
let bulkDialog = $state(false);
let bulkText = $state("");
let bulkBusy = $state(false);
let bulkError = $state("");
let signerProfileLabel = $state("");
let templateFilterCat = $state("ALL");
let assetUploadKind = $state<LetterAssetRecord["kind"]>("SIGNATURE");

// Derived flags & layout
const locked = $derived(status !== "DRAFT" || Boolean(signDocumentId) || !canWrite);
const docxLocked = $derived(
	Boolean(signDocumentId) || ["SIGNED", "PUBLISHED", "REVOKED"].includes(status),
);
const currentUserId = $derived(session.userId ?? null);
const hasDeclinedSigner = $derived(signersStatus.some((s) => s.status === "DECLINED"));
const minPendingStep = $derived.by(() => {
	const pending = signersStatus.filter((s) => s.status === "PENDING");
	return pending.length ? Math.min(...pending.map((s) => s.step_order)) : null;
});
function canActOnSigner(s: SignerStatusRecord): boolean {
	if (s.status !== "PENDING" || hasDeclinedSigner) return false;
	if (minPendingStep !== null && s.step_order > minPendingStep) return false;
	return Boolean(currentUserId) && s.signer_user_id === currentUserId;
}
const myActiveSlot = $derived(signersStatus.find((s) => canActOnSigner(s)) ?? null);
const currentTurnSigner = $derived(
	signersStatus.find((s) => s.status === "PENDING" && s.step_order === minPendingStep) ?? null,
);
const isMultiOrOtherSigner = $derived(
	signers.length > 1 ||
		(signers.length === 1 && Boolean(signers[0].user_id) && signers[0].user_id !== currentUserId),
);
const canRequestSigning = $derived(
	canWrite && !signDocumentId && status === "DRAFT" && signers.length > 0,
);
const canDirectSign = $derived(
	canApprove &&
		Boolean(letterId) &&
		!signDocumentId &&
		status === "DRAFT" &&
		!isMultiOrOtherSigner &&
		(signers.length === 0 || !signers[0].user_id || signers[0].user_id === currentUserId),
);
const studioGridClass = $derived(
	showLeftPanel && showRightPanel
		? "xl:grid-cols-[17rem_minmax(0,1fr)_19rem]"
		: showLeftPanel
			? "xl:grid-cols-[17rem_minmax(0,1fr)]"
			: showRightPanel
				? "xl:grid-cols-[minmax(0,1fr)_19rem]"
				: "xl:grid-cols-[minmax(0,1fr)]",
);
const institution = $derived(session.activeContext?.workspace_name ?? "");
const selectedLetterhead = $derived(
	letterheads.find((lh) => lh.id === letterheadId) ??
		letterheads.find((lh) => lh.is_default) ??
		null,
);
const resolvedLayout = $derived.by(() => {
	const merged: PrintProfile = {
		...baseProfile,
		paper: design.paper,
		custom_width_mm: design.custom_width_mm,
		custom_height_mm: design.custom_height_mm,
		orientation: design.orientation,
		margin_mm: design.margin_mm,
		font_family: design.font_family,
		font_size_pt: design.font_size_pt,
		line_height: design.line_height,
		place: design.place || baseProfile.place,
		letterhead: selectedLetterhead
			? normalizeProfile({ ...baseProfile, letterhead: selectedLetterhead.config_json }, institution).letterhead
			: baseProfile.letterhead,
	};
	return resolveLayout(merged, "letters");
});
const contentWidthMm = $derived(
	Math.max(40, resolvedLayout.widthMm - resolvedLayout.margin.left - resolvedLayout.margin.right),
);
const contentHeightMm = $derived(
	Math.max(40, resolvedLayout.heightMm - resolvedLayout.margin.top - resolvedLayout.margin.bottom),
);
const activeSigner = $derived(signers[activeSignerIdx] ?? signers[0] ?? null);
const verifyUrl = $derived(
	verificationToken && typeof window !== "undefined"
		? `${window.location.origin}/verify/token/${verificationToken}`
		: "https://verifikasi.edutren.id/contoh",
);
const filteredTemplates = $derived(
	templates.filter((t) => templateFilterCat === "ALL" || t.category === templateFilterCat),
);
const pageCountEst = $derived(
	Math.max(1, (body.split("[PAGE_BREAK]").length) + Math.floor(body.replace(/<[^>]*>/g, "").length / 2600)),
);
const overflowWarning = $derived(body.replace(/<[^>]*>/g, "").length > 2600 && !body.includes("[PAGE_BREAK]"));

function currentSnapshot() {
	return JSON.stringify({ title, body, recipient, recipientRole, recipientAddress, attachment, classification, letterDate, letterheadId, headerText, footerText, design, signers, qrConfig });
}

function pushUndo() {
	const snap = currentSnapshot();
	if (snap === lastSnapshot) return;
	if (lastSnapshot) {
		undoStack = [...undoStack.slice(-24), lastSnapshot];
		redoStack = [];
	}
	lastSnapshot = snap;
	scheduleAutosave();
}

function restoreSnapshot(snap: string) {
	try {
		const s = JSON.parse(snap);
		title = s.title ?? "";
		body = s.body ?? "";
		recipient = s.recipient ?? "";
		recipientRole = s.recipientRole ?? "";
		recipientAddress = s.recipientAddress ?? "";
		attachment = s.attachment ?? "";
		classification = s.classification ?? "";
		letterDate = s.letterDate ?? letterDate;
		letterheadId = s.letterheadId ?? "";
		headerText = s.headerText ?? "";
		footerText = s.footerText ?? "";
		if (s.design) design = s.design;
		if (Array.isArray(s.signers)) signers = s.signers;
		if (s.qrConfig) qrConfig = s.qrConfig;
		lastSnapshot = snap;
		setEditorHtml(body);
	} catch {
		// ignore corrupt snapshot
	}
}

function undo() {
	if (!undoStack.length || locked) return;
	const prev = undoStack[undoStack.length - 1];
	undoStack = undoStack.slice(0, -1);
	redoStack = [...redoStack, currentSnapshot()];
	restoreSnapshot(prev);
}

function redo() {
	if (!redoStack.length || locked) return;
	const next = redoStack[redoStack.length - 1];
	redoStack = redoStack.slice(0, -1);
	undoStack = [...undoStack, currentSnapshot()];
	restoreSnapshot(next);
}

function scheduleAutosave() {
	if (!letterId || locked) return;
	if (autosaveTimer) clearTimeout(autosaveTimer);
	autosaveTimer = setTimeout(() => {
		autosaveTimer = null;
		void saveLetter(false, true);
	}, 2500);
}

/** Writes a waiting automatic save at once, before its letter leaves the screen. */
async function flushAutosave() {
	if (!autosaveTimer) return;
	clearTimeout(autosaveTimer);
	autosaveTimer = null;
	await saveLetter(false, true);
}
onDestroy(() => {
	void flushAutosave();
});

const unsaved = $derived(canWrite && !locked && !loading && lastSnapshot !== savedSnapshot);
let leaving = false;
const askToLeave = () =>
	confirmDialog({
		title: "Buang surat ini?",
		message: "Surat belum disimpan. Isian yang sudah Anda ketik akan hilang.",
		confirmLabel: "Buang",
		cancelLabel: "Lanjut menulis",
	});
beforeNavigate((navigation) => {
	// A stored draft saves itself; only a letter that was never stored can get lost.
	if (leaving || letterId || !unsaved) return;
	navigation.cancel();
	const target = navigation.to?.url;
	if (!target || navigation.willUnload) return;
	void askToLeave().then((leave) => {
		if (!leave) return;
		leaving = true;
		void goto(target);
	});
});

/** Limits apply when a field is left, so typing "12" is not corrected at the "1". */
function tidyNumbers() {
	if (locked) return;
	if (!letterDate) letterDate = isoDate(new Date());
	design = tidyDesign(design);
	qrConfig = tidyQr(qrConfig, contentWidthMm, contentHeightMm);
	signers = signers.map(tidySigner);
	pushUndo();
}

function pickLetterhead(id: string) {
	if (locked) return;
	letterheadId = id;
	pushUndo();
}

onMount(async () => {
	try {
		const [loadedProfile, tplRes, lhRes, spRes, assetRes, userRes] = await Promise.all([
			loadPrintProfile(),
			session.client.apiList<{ data: LetterTemplateRecord[] }>("/letters/templates", "limit=100").then((r) => r.data ?? []).catch(() => [] as LetterTemplateRecord[]),
			session.client.api<LetterheadRecord[]>("/letters/letterheads").catch(() => [] as LetterheadRecord[]),
			session.client.api<SignerProfileRecord[]>("/letters/signer-profiles").catch(() => [] as SignerProfileRecord[]),
			session.client.api<LetterAssetRecord[]>("/letters/assets").catch(() => [] as LetterAssetRecord[]),
			session.client.apiList<{ data?: RefUser[] }>("/refs/users", "limit=200").then((r) => (Array.isArray(r?.data) ? r.data : [])).catch(() => [] as RefUser[]),
		]);
		baseProfile = loadedProfile;
		design = {
			...defaultDesign(),
			paper: loadedProfile.paper === "CR80" ? "A4" : loadedProfile.paper,
			orientation: loadedProfile.orientation,
			margin_mm: { ...loadedProfile.margin_mm },
			font_family: loadedProfile.font_family,
			font_size_pt: loadedProfile.font_size_pt,
			line_height: loadedProfile.line_height,
			place: loadedProfile.place ?? "",
		};
		templates = tplRes.filter((t) => t.status !== "ARCHIVED");
		letterheads = lhRes ?? [];
		signerProfiles = spRes ?? [];
		workspaceUsers = userRes;
		assets = assetRes ?? [];
		const defLh = letterheads.find((lh) => lh.is_default);
		if (defLh) letterheadId = defLh.id;

		const id = page.url.searchParams.get("id");
		if (id) {
			await loadLetter(id);
		} else {
			const asked = page.url.searchParams.get("template");
			const defTpl = templates.find((t) => t.id === asked) ?? templates.find((t) => t.is_default);
			if (defTpl) await applyTemplate(defTpl, false);
			if (asked && defTpl?.id === asked) {
				// Show the template as it is, not with the letterhead a new letter would get.
				letterheadId = defTpl.letterhead_id ?? "";
				notice = `Templat "${defTpl.name}" terbuka. Setelah diubah, tekan Simpan ke templat di panel Templat.`;
			}
		}
		markSaved();
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat studio surat.";
	} finally {
		loading = false;
		await tick();
		setEditorHtml(body);
	}
});

function markSaved() {
	lastSnapshot = currentSnapshot();
	savedSnapshot = lastSnapshot;
	autosaveFailed = false;
}

async function loadLetter(id: string) {
	const rec = await session.client.api<LetterRecord>(`/letters/${encodeURIComponent(id)}`);
	letterId = rec.id;
	letterNumber = rec.letter_number;
	manualNumber = Boolean(rec.number_manual);
	status = rec.status;
	versionNo = rec.version_no ?? 1;
	verificationToken = rec.verification_token ?? null;
	signDocumentId = rec.sign_document_id;
	signersStatus = Array.isArray(rec.signers_status) ? rec.signers_status : [];
	templateId = rec.template_id ?? "";
	category = templates.find((t) => t.id === templateId)?.category ?? category;
	letterheadId = rec.letterhead_id ?? "";
	title = rec.title;
	recipient = rec.recipient ?? "";
	recipientRole = rec.recipient_role ?? "";
	recipientAddress = rec.recipient_address ?? "";
	attachment = rec.attachment ?? "";
	classification = rec.classification_code ?? "";
	letterDate = rec.letter_date ?? letterDate;
	headerText = rec.header_text ?? "";
	footerText = rec.footer_text ?? "";
	body = sanitizeLetterHtml(rec.body);
	if (rec.design_json && Object.keys(rec.design_json).length) {
		design = { ...defaultDesign(), ...rec.design_json, margin_mm: { ...defaultDesign().margin_mm, ...(rec.design_json.margin_mm ?? {}) } };
	}
	const loadedSigners = normalizeSigners(rec.signers_json);
	signers = loadedSigners.length ? loadedSigners : [newSignerBlock("Kepala Lembaga", "")];
	if (rec.qr_config_json && Object.keys(rec.qr_config_json).length) {
		qrConfig = { ...defaultQrConfig(), ...rec.qr_config_json };
	}
	undoStack = [];
	redoStack = [];
	markSaved();
	revisions = await session.client.api<LetterRevisionRecord[]>(`/letters/${encodeURIComponent(id)}/revisions`).catch(() => []);
}

function setEditorHtml(html: string) {
	if (editor) editor.innerHTML = sanitizeLetterHtml(html || "<p></p>");
}

function onEditorInput() {
	body = sanitizeLetterHtml(editor?.innerHTML ?? "");
	pushUndo();
}

function exec(cmd: string, value?: string) {
	if (locked) return;
	editor?.focus();
	document.execCommand(cmd, false, value);
	onEditorInput();
}

function insertText(text: string) {
	if (locked) return;
	editor?.focus();
	document.execCommand("insertText", false, text);
	onEditorInput();
}

function insertTable() {
	exec(
		"insertHTML",
		"<table><tbody><tr><td>Hari/Tanggal</td><td>:</td><td></td></tr><tr><td>Waktu</td><td>:</td><td></td></tr><tr><td>Tempat</td><td>:</td><td></td></tr><tr><td>Acara</td><td>:</td><td></td></tr></tbody></table><p></p>",
	);
}

function insertPageBreak() {
	insertText("\n[PAGE_BREAK]\n");
}

async function applyTemplate(tpl: LetterTemplateRecord, confirmReplace = true) {
	if (locked) return;
	if (confirmReplace && body.replace(/<[^>]*>/g, "").trim() && !(await confirmDialog({ title: "Pakai templat ini?", message: "Isi dan tata letak surat yang sekarang akan diganti.", confirmLabel: "Ganti isi surat" }))) return;
	templateId = tpl.id;
	category = tpl.category;
	classification = tpl.classification_code;
	if (!title.trim()) title = tpl.name;
	if (tpl.letterhead_id) letterheadId = tpl.letterhead_id;
	headerText = tpl.header_text ?? "";
	footerText = tpl.footer_text ?? "";
	if (tpl.design_json && Object.keys(tpl.design_json).length) {
		design = { ...design, ...tpl.design_json, margin_mm: { ...design.margin_mm, ...(tpl.design_json.margin_mm ?? {}) } };
	}
	const sgs = normalizeSigners(tpl.signers_json);
	if (sgs.length) signers = sgs;
	else if (tpl.signer_role) signers = [{ ...signers[0], role_title: tpl.signer_role }];
	if (tpl.qr_config_json && Object.keys(tpl.qr_config_json).length) {
		qrConfig = { ...qrConfig, ...tpl.qr_config_json };
	}
	body = looksLikeHtml(tpl.body) ? sanitizeLetterHtml(tpl.body) : plainTextToHtml(tpl.body);
	setEditorHtml(body);
	pushUndo();
}

async function saveLetter(saveRevision = true, silent = false): Promise<boolean> {
	if (!title.trim() || !body.replace(/<[^>]*>/g, "").trim()) {
		if (!silent) error = "Perihal dan isi surat wajib diisi.";
		return false;
	}
	if (autosaveTimer) {
		clearTimeout(autosaveTimer);
		autosaveTimer = null;
	}
	if (silent) autosaving = true;
	else saving = true;
	error = null;
	if (!silent) notice = null;

	const sent = currentSnapshot();
	// An empty text clears the stored one; leaving it out would keep the old value.
	const payload = {
		title: title.trim(),
		body,
		recipient: recipient.trim(),
		recipient_role: recipientRole.trim(),
		recipient_address: recipientAddress.trim(),
		attachment: attachment.trim(),
		classification_code: classification.trim(),
		letter_date: letterDate || null,
		letterhead_id: letterheadId || null,
		design_json: design,
		signers_json: signers,
		qr_config_json: qrConfig,
		header_text: headerText.trim(),
		footer_text: footerText.trim(),
	};
	try {
		let saved: LetterRecord;
		if (letterId) {
			saved = (
				await session.client.apiWrite<LetterRecord>(`/letters/${encodeURIComponent(letterId)}`, {
					method: "PATCH",
					body: JSON.stringify({ ...payload, save_revision: saveRevision }),
				})
			).data;
		} else {
			saved = (
				await session.client.apiWrite<LetterRecord>("/letters", {
					method: "POST",
					body: JSON.stringify({
						...payload,
						kind: category,
						template_id: templateId || null,
						letter_number: manualNumber && letterNumber.trim() ? letterNumber.trim() : null,
						unit_code: unitCode.trim() || null,
					}),
				})
			).data;
			replaceState(`?id=${encodeURIComponent(saved.id)}`, {});
		}
		letterId = saved.id;
		letterNumber = saved.letter_number;
		status = saved.status;
		versionNo = saved.version_no ?? 1;
		verificationToken = saved.verification_token ?? verificationToken;
		savedSnapshot = sent;
		autosaveFailed = false;
		lastSavedAt = new Date().toLocaleTimeString("id-ID", { hour: "2-digit", minute: "2-digit" });
		if (!silent) {
			notice = `Tersimpan (${saved.letter_number}, versi ${versionNo}).`;
			revisions = await session.client.api<LetterRevisionRecord[]>(`/letters/${encodeURIComponent(saved.id)}/revisions`).catch(() => revisions);
		}
		return true;
	} catch (e) {
		if (silent) autosaveFailed = true;
		else error = e instanceof Error ? e.message : "Gagal menyimpan surat.";
		return false;
	} finally {
		saving = false;
		autosaving = false;
	}
}

async function changeStatus(next: string, reason?: string) {
	if (!letterId) {
		error = "Simpan surat terlebih dahulu sebelum mengubah status.";
		return;
	}
	error = null;
	try {
		const res = await session.client.apiWrite<LetterRecord>(`/letters/${encodeURIComponent(letterId)}/status`, {
			method: "POST",
			body: JSON.stringify({ status: next, reason }),
		});
		status = res.data.status;
		cancelDialog = false;
		cancelReason = "";
		notice = `Status surat diperbarui ke ${LETTER_STATUS_LABELS[status] ?? status}.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengubah status surat.";
	}
}

async function requestSigning() {
	if (!signers.length) {
		error = "Tambahkan minimal satu penanda tangan terlebih dahulu.";
		inspectorTab = "ttd";
		return;
	}
	const missingUser = signers.find((s) => !s.user_id?.trim());
	if (missingUser) {
		error = `Pilih akun pengguna untuk penanda tangan "${missingUser.full_name || missingUser.role_title || "Pejabat"}" di panel TTD.`;
		activeSignerIdx = signers.indexOf(missingUser);
		inspectorTab = "ttd";
		return;
	}
	if (!(await confirmDialog({ title: `Ajukan ke ${signers.length} penanda tangan?`, message: "Isi surat dikunci. Setiap penanda tangan memproses gilirannya sendiri secara berurutan.", confirmLabel: "Ajukan", tone: "primary" }))) return;

	if (!locked) {
		const ok = await saveLetter(true, false);
		if (!ok || !letterId) return;
	}
	if (!letterId) return;

	saving = true;
	error = null;
	try {
		const res = await session.client.apiWrite<{
			status: string;
			sign_document_id: string;
			verification_token: string;
			signers: SignerStatusRecord[];
		}>(`/letters/${encodeURIComponent(letterId)}/request-signing`, {
			method: "POST",
			body: JSON.stringify({}),
		});
		signDocumentId = res.data.sign_document_id;
		verificationToken = res.data.verification_token;
		status = res.data.status || "PENDING";
		signersStatus = Array.isArray(res.data.signers) ? res.data.signers : [];
		notice = "Surat diajukan untuk tanda tangan. Setiap penanda tangan harus memproses gilirannya dari akun masing-masing.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengajukan surat untuk tanda tangan.";
	} finally {
		saving = false;
	}
}

async function processMySignSlot(signerId: string, decision: "SIGNED" | "DECLINED", note?: string) {
	if (!signDocumentId || !letterId) return;
	if (decision === "SIGNED" && !(await confirmDialog({ title: "Tanda tangani surat ini?", message: "Tanda tangan Anda dibubuhkan pada giliran ini.", confirmLabel: "Tanda tangani", tone: "primary" }))) return;
	saving = true;
	error = null;
	try {
		await session.client.apiWrite(`/sign/${encodeURIComponent(signDocumentId)}/sign`, {
			method: "POST",
			body: JSON.stringify({ signer_id: signerId, decision, note: note?.trim() || undefined }),
		});
		declineDialog = false;
		declineTargetId = null;
		declineNote = "";
		await loadLetter(letterId);
		notice = decision === "SIGNED"
			? "Tanda tangan Anda berhasil dicatat."
			: "Penolakan tanda tangan berhasil dicatat.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memproses tanda tangan.";
	} finally {
		saving = false;
	}
}

async function signCurrent() {
	if (!letterId) {
		error = "Simpan surat terlebih dahulu sebelum menandatangani.";
		return;
	}
	if (!(await confirmDialog({ title: "Tanda tangani dan segel surat?", message: "Setelah ditandatangani, isi surat tidak dapat diubah langsung.", confirmLabel: "Tanda tangani", tone: "primary" }))) return;
	if (!locked) {
		const ok = await saveLetter(true, false);
		if (!ok) return;
	}
	saving = true;
	error = null;
	try {
		const res = await session.client.apiWrite<{ sign_document_id: string; verification_token: string }>(
			`/letters/${encodeURIComponent(letterId)}/sign`,
			{ method: "POST", body: JSON.stringify({}) },
		);
		signDocumentId = res.data.sign_document_id;
		verificationToken = res.data.verification_token;
		await loadLetter(letterId);
		notice = "Surat berhasil ditandatangani dan disegel dengan QR verifikasi.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menandatangani surat.";
	} finally {
		saving = false;
	}
}

async function cloneLetter(mode: "revise" | "duplicate") {
	if (!letterId) return;
	error = null;
	try {
		const res = await session.client.apiWrite<LetterRecord>(`/letters/${encodeURIComponent(letterId)}/${mode}`, {
			method: "POST",
			body: JSON.stringify({}),
		});
		await goto(`${viewHref(code, "editor")}?id=${encodeURIComponent(res.data.id)}`);
		await loadLetter(res.data.id);
		setEditorHtml(body);
		notice = mode === "revise" ? `Revisi baru dibuat: ${res.data.letter_number}.` : `Duplikat dibuat: ${res.data.letter_number}.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyalin surat.";
	}
}

async function exportBinary(kind: "pdf" | "docx" | "csv") {
	if (kind !== "csv" && !letterId) {
		error = "Simpan surat terlebih dahulu sebelum mengekspor.";
		return;
	}
	if (kind === "docx" && docxLocked) {
		error = "Surat yang sudah diajukan atau ditandatangani tidak dapat diunduh sebagai DOCX. Unduh sebagai PDF.";
		return;
	}
	error = null;
	try {
		// Persist any unsaved draft edits (header, footer, letterhead, QR, body)
		// before requesting the server-rendered PDF or DOCX.
		if (kind !== "csv" && !locked && canWrite && letterId) {
			const ok = await saveLetter(false, true);
			if (!ok) {
				error = "Perubahan terakhir belum tersimpan, jadi berkas belum dibuat. Tekan Simpan untuk melihat penyebabnya.";
				return;
			}
		}
		const blob =
			kind === "pdf"
				? await session.client.downloadLetterPdf(letterId!)
				: kind === "docx"
					? await session.client.downloadLetterDocx(letterId!)
					: await session.client.exportLettersCsv();
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download =
			kind === "csv"
				? "register-surat-keluar.csv"
				: `${(letterNumber || "surat").replace(/[^a-zA-Z0-9_-]+/g, "-")}.${kind}`;
		a.click();
		URL.revokeObjectURL(url);
	} catch (e) {
		error = e instanceof Error ? e.message : `Gagal mengekspor ${kind.toUpperCase()}.`;
	}
}

async function runBulkMerge() {
	if (!templateId) {
		bulkError = "Pilih templat terlebih dahulu di panel Templat.";
		return;
	}
	const recipients = parseRecipients(bulkText);
	if (!recipients.length) {
		bulkError = "Isi minimal satu penerima. Pisahkan nama, jabatan, dan alamat dengan titik koma.";
		return;
	}
	bulkBusy = true;
	bulkError = "";
	try {
		const res = await session.client.apiWrite<LetterRecord[]>("/letters/bulk-generate", {
			method: "POST",
			body: JSON.stringify({
				template_id: templateId,
				unit_code: unitCode.trim() || null,
				letter_date: letterDate || null,
				recipients,
			}),
		});
		bulkDialog = false;
		bulkText = "";
		notice = `${res.data?.length ?? recipients.length} draf surat massal berhasil dibuat bernomor otomatis.`;
	} catch (e) {
		bulkError = e instanceof Error ? e.message : "Gagal membuat surat massal.";
	} finally {
		bulkBusy = false;
	}
}

async function restoreRev(revId: string) {
	if (!letterId || locked) return;
	if (!(await confirmDialog({ title: "Pulihkan versi ini?", message: "Isi surat yang sekarang diganti dengan versi yang dipilih.", confirmLabel: "Pulihkan" }))) return;
	try {
		const res = await session.client.apiWrite<LetterRecord>(
			`/letters/${encodeURIComponent(letterId)}/revisions/${encodeURIComponent(revId)}/restore`,
			{ method: "POST", body: JSON.stringify({}) },
		);
		await loadLetter(res.data.id);
		setEditorHtml(body);
		notice = "Versi surat berhasil dipulihkan.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memulihkan versi.";
	}
}

async function uploadAssetFile(event: Event, kind: LetterAssetRecord["kind"], applyTo?: (url: string) => void) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	input.value = "";
	if (!file) return;
	const max = kind === "LETTERHEAD" || kind === "BODY_IMAGE" ? MAX_HEADER_IMAGE_BYTES : MAX_LOGO_BYTES;
	if (!["image/png", "image/jpeg", "image/webp", "image/svg+xml"].includes(file.type)) {
		error = "Format berkas harus PNG, JPG, WebP, atau SVG.";
		return;
	}
	if (file.size > max) {
		error = `Ukuran berkas maksimal ${Math.round(max / 1024)} KB.`;
		return;
	}
	const dataUrl = await new Promise<string>((resolve, reject) => {
		const r = new FileReader();
		r.onload = () => resolve(String(r.result));
		r.onerror = () => reject(new Error("Gagal membaca berkas."));
		r.readAsDataURL(file);
	});
	try {
		const res = await session.client.apiWrite<LetterAssetRecord>("/letters/assets", {
			method: "POST",
			body: JSON.stringify({
				kind,
				name: file.name.slice(0, 120),
				mime_type: file.type,
				data_base64: dataUrl,
			}),
		});
		assets = [res.data, ...assets];
		applyTo?.(res.data.data_url);
		notice = `Aset "${res.data.name}" diunggah.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal mengunggah aset.";
	}
}

async function deleteAsset(id: string) {
	if (!(await confirmDialog({ title: "Hapus gambar ini?", message: "Gambar tidak lagi tersedia untuk surat baru." }))) return;
	try {
		await session.client.apiWrite(`/letters/assets/${encodeURIComponent(id)}`, { method: "DELETE" });
		assets = assets.filter((a) => a.id !== id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus aset.";
	}
}

function updateSigner(idx: number, patch: Partial<SignerBlock>) {
	signers = signers.map((s, i) => (i === idx ? { ...s, ...patch } : s));
	pushUndo();
}

function moveSigner(idx: number, dir: -1 | 1) {
	const to = idx + dir;
	if (to < 0 || to >= signers.length) return;
	const next = [...signers];
	const [item] = next.splice(idx, 1);
	next.splice(to, 0, item);
	signers = next.map((s, i) => ({ ...s, step_order: i + 1 }));
	activeSignerIdx = to;
	pushUndo();
}

async function saveCurrentSignerProfile() {
	if (!activeSigner || !signerProfileLabel.trim()) {
		error = "Isi label profil penandatangan terlebih dahulu.";
		return;
	}
	try {
		const res = await session.client.apiWrite<SignerProfileRecord>("/letters/signer-profiles", {
			method: "POST",
			body: JSON.stringify({
				label: signerProfileLabel.trim(),
				opening_phrase: activeSigner.opening_phrase || null,
				role_title: activeSigner.role_title || "Pejabat",
				full_name: activeSigner.full_name || "Nama Pejabat",
				identity_label: activeSigner.identity_label || "NIP",
				identity_number: activeSigner.identity_number || null,
				rank_title: activeSigner.rank_title || null,
				extra_info: activeSigner.extra_info || null,
			}),
		});
		signerProfiles = [res.data, ...signerProfiles];
		signerProfileLabel = "";
		notice = `Profil penandatangan "${res.data.label}" tersimpan.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan profil penandatangan.";
	}
}

function applySignerProfile(sp: SignerProfileRecord) {
	const sigAsset = assets.find((a) => a.id === sp.signature_asset_id);
	const stpAsset = assets.find((a) => a.id === sp.stamp_asset_id);
	const block: SignerBlock = {
		...newSignerBlock(sp.role_title, sp.full_name, signers.length + 1),
		opening_phrase: sp.opening_phrase ?? "",
		identity_label: sp.identity_label ?? "NIP",
		identity_number: sp.identity_number ?? "",
		rank_title: sp.rank_title ?? "",
		signature_url: sigAsset?.data_url ?? "",
		stamp_url: stpAsset?.data_url ?? "",
		extra_info: sp.extra_info ?? "",
	};
	const blank = signers.findIndex(isBlankSigner);
	if (blank >= 0) {
		signers = signers.map((s, i) => (i === blank ? { ...block, step_order: s.step_order } : s));
		activeSignerIdx = blank;
	} else {
		signers = [...signers, block];
		activeSignerIdx = signers.length - 1;
	}
	pushUndo();
}

function openTemplateDialog() {
	tplName = title.trim();
	tplDesc = "";
	tplSignerRole = signers[0]?.role_title ?? "Kepala Lembaga";
	tplRequestable = false;
	tplFavorite = false;
	tplDefault = false;
	tplError = "";
	templateDialog = true;
}

/** What a template keeps of the letter on screen. */
const templateContent = () => ({
	category,
	classification_code: classification.trim() || "UMUM",
	body,
	signer_role: signers[0]?.role_title || "Kepala Lembaga",
	letterhead_id: letterheadId || null,
	number_kind: category,
	design_json: design,
	signers_json: signers,
	qr_config_json: qrConfig,
	header_text: headerText.trim(),
	footer_text: footerText.trim(),
});

async function saveTemplate() {
	if (!tplName.trim() || !tplSignerRole.trim()) {
		tplError = "Nama templat dan jabatan penandatangan wajib diisi.";
		return;
	}
	try {
		const res = await session.client.apiWrite<LetterTemplateRecord>("/letters/templates", {
			method: "POST",
			body: JSON.stringify({
				name: tplName.trim(),
				...templateContent(),
				description: tplDesc.trim() || null,
				signer_role: tplSignerRole.trim(),
				requestable: tplRequestable,
				is_favorite: tplFavorite,
				is_default: tplDefault,
				}),
		});
		templates = [...templates, res.data];
		templateId = res.data.id;
		templateDialog = false;
		notice = `Templat "${res.data.name}" tersimpan lengkap dengan desain & penandatangan.`;
	} catch (e) {
		tplError = e instanceof Error ? e.message : "Gagal menyimpan templat.";
	}
}

let savingTemplate = $state(false);
const openTemplate = $derived(templates.find((t) => t.id === templateId) ?? null);
/** Writes what is on screen back into the template that was opened. */
async function updateTemplate() {
	const tpl = openTemplate;
	if (!tpl) return;
	if (!(await confirmDialog({ title: `Simpan ke templat "${tpl.name}"?`, message: "Isi, kop, penandatangan, dan QR templat diganti dengan yang tampil sekarang. Surat yang sudah dibuat tidak berubah.", confirmLabel: "Simpan ke templat" }))) return;
	savingTemplate = true;
	error = null;
	try {
		const res = await session.client.apiWrite<LetterTemplateRecord>(`/letters/templates/${encodeURIComponent(tpl.id)}`, {
			method: "PATCH",
			body: JSON.stringify(templateContent()),
		});
		templates = templates.map((t) => (t.id === tpl.id ? res.data : t));
		markSaved();
		notice = `Templat "${res.data.name}" diperbarui.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memperbarui templat.";
	} finally {
		savingTemplate = false;
	}
}

async function toggleTemplateFav(tpl: LetterTemplateRecord) {
	try {
		const res = await session.client.apiWrite<LetterTemplateRecord>(`/letters/templates/${encodeURIComponent(tpl.id)}`, {
			method: "PATCH",
			body: JSON.stringify({ is_favorite: !tpl.is_favorite }),
		});
		templates = templates.map((t) => (t.id === tpl.id ? res.data : t));
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memperbarui favorit.";
	}
}

async function duplicateTemplate(tpl: LetterTemplateRecord) {
	try {
		const res = await session.client.apiWrite<LetterTemplateRecord>(`/letters/templates/${encodeURIComponent(tpl.id)}/duplicate`, {
			method: "POST",
			body: JSON.stringify({}),
		});
		templates = [...templates, res.data];
		notice = `Templat "${res.data.name}" dibuat.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menduplikasi templat.";
	}
}

async function deleteTemplate(id: string) {
	if (!(await confirmDialog({ title: "Hapus templat ini?", message: "Surat yang sudah dibuat tidak berubah." }))) return;
	try {
		await session.client.apiWrite(`/letters/templates/${encodeURIComponent(id)}`, { method: "DELETE" });
		templates = templates.filter((t) => t.id !== id);
		if (templateId === id) templateId = "";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menghapus templat.";
	}
}

async function newLetter() {
	await flushAutosave();
	letterId = null;
	letterNumber = "";
	manualNumber = false;
	unitCode = "";
	status = "DRAFT";
	versionNo = 1;
	verificationToken = null;
	signDocumentId = null;
	signersStatus = [];
	signers = [newSignerBlock("Kepala Lembaga", "", 1)];
	qrConfig = defaultQrConfig();
	activeSignerIdx = 0;
	templateId = "";
	letterheadId = letterheads.find((lh) => lh.is_default)?.id ?? "";
	category = "UNDANGAN";
	title = "";
	recipient = "";
	recipientRole = "";
	recipientAddress = "";
	attachment = "";
	classification = "";
	letterDate = isoDate(new Date());
	headerText = "";
	footerText = "";
	body = "";
	revisions = [];
	undoStack = [];
	redoStack = [];
	lastSavedAt = "";
	notice = null;
	error = null;
	setEditorHtml("");
	markSaved();
	replaceState("?", {});
}

function userNameById(uid?: string): string {
	if (!uid) return "";
	return workspaceUsers.find((u) => u.id === uid)?.label ?? "";
}
</script>

{#snippet alignIcon(side: "left" | "center" | "right" | "full")}
	<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
		{#each [14, side === "full" ? 14 : 8, 14, side === "full" ? 14 : 8] as width, i (i)}
			<line
				x1={side === "right" ? 15 - width : side === "center" ? 8 - width / 2 : 1}
				x2={side === "right" ? 15 : side === "center" ? 8 + width / 2 : 1 + width}
				y1={3 + i * 3.4}
				y2={3 + i * 3.4}
			/>
		{/each}
	</svg>
{/snippet}

<svelte:window
	onbeforeunload={(event) => {
		if (unsaved) event.preventDefault();
	}}
/>

<div class="flex min-h-svh flex-col bg-slate-100 xl:h-svh xl:overflow-hidden">
	<header class="z-20 flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 bg-white px-3 py-2 xl:shrink-0">
		<div class="flex min-w-0 flex-wrap items-center gap-2">
			<Button size="sm" variant="ghost" icon="arrow-left" href={`/modules/${code}`} label="Kembali ke daftar surat">Kembali</Button>
			<div class="min-w-0">
				<h1 class="truncate text-sm font-semibold text-slate-900 sm:text-base">
					{letterId && letterNumber ? `Studio Surat · ${letterNumber}` : "Studio Surat"}
				</h1>
			</div>
			<span class="whitespace-nowrap rounded-full bg-slate-100 px-2.5 py-1 text-xs font-medium text-slate-700">
				{LETTER_STATUS_LABELS[status] ?? status} · v{versionNo}{#if autosaving} · Menyimpan...{:else if lastSavedAt && !autosaveFailed} · {lastSavedAt}{/if}
			</span>
			{#if autosaveFailed}<span role="status" class="text-xs font-medium text-red-700">Belum tersimpan, tekan Simpan</span>{/if}
		</div>
		<div class="flex flex-wrap items-center gap-1.5">
			<button
				type="button"
				class="hidden min-h-9 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700 xl:inline-flex {showLeftPanel ? 'border-teal-300 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
				aria-pressed={showLeftPanel}
				aria-controls="letter-left-panel"
				onclick={() => (showLeftPanel = !showLeftPanel)}
			>
				<Icon name="panel-left" size={14} />
				<span>Panel kiri</span>
			</button>
			<button
				type="button"
				class="hidden min-h-9 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700 xl:inline-flex {showRightPanel ? 'border-teal-300 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700 hover:bg-slate-50'}"
				aria-pressed={showRightPanel}
				aria-controls="letter-right-panel"
				onclick={() => (showRightPanel = !showRightPanel)}
			>
				<Icon name="panel-right" size={14} />
				<span>Panel kanan</span>
			</button>
			{#if letterId}<Button size="sm" icon="plus" onclick={newLetter}>Baru</Button>{/if}
			<Button size="sm" icon="rotate-ccw" onclick={undo} disabled={locked || !undoStack.length} label="Urungkan">Urungkan</Button>
			<Button size="sm" icon="rotate-cw" onclick={redo} disabled={locked || !redoStack.length} label="Ulangi">Ulangi</Button>
			<Button size="sm" icon="download" onclick={() => exportBinary("pdf")} disabled={!letterId}>PDF</Button>
			{#if !docxLocked}
				<Button size="sm" icon="file-text" onclick={() => exportBinary("docx")} disabled={!letterId}>DOCX</Button>
			{/if}
			<Button size="sm" icon="table" onclick={() => exportBinary("csv")} label="Unduh daftar surat keluar (CSV)">Daftar surat</Button>
			{#if canWrite}
				<Button size="sm" icon="users" onclick={() => { bulkError = ""; bulkDialog = true; }} reason={templateId ? null : "Pilih templat di panel Templat dulu"}>Surat massal</Button>
			{/if}
			<Button size="sm" icon="printer" onclick={() => window.print()} disabled={loading}>Cetak</Button>
			{#if myActiveSlot}
				<Button size="sm" variant="primary" icon="shield-check" onclick={() => void processMySignSlot(myActiveSlot.id, "SIGNED")} disabled={saving}>Tanda tangani</Button>
				<Button size="sm" variant="danger" icon="x-circle" onclick={() => { declineTargetId = myActiveSlot.id; declineNote = ""; declineDialog = true; }} disabled={saving}>Tolak</Button>
			{:else if canRequestSigning && isMultiOrOtherSigner}
				<Button size="sm" variant="primary" icon="send" onclick={requestSigning} loading={saving} disabled={loading}>Ajukan TTD</Button>
			{:else if canDirectSign}
				<Button size="sm" icon="shield-check" onclick={signCurrent} disabled={saving}>Tanda tangani</Button>
			{/if}
			{#if canRequestSigning && !isMultiOrOtherSigner && letterId}
				<Button size="sm" icon="send" onclick={requestSigning} disabled={saving || loading}>Ajukan TTD</Button>
			{/if}
			{#if canWrite && !locked}
				<Button size="sm" variant="primary" icon="check" onclick={() => saveLetter(true, false)} loading={saving} disabled={loading}>
					{letterId ? "Simpan" : "Simpan draf"}
				</Button>
			{/if}
		</div>
	</header>

	{#if !canWrite || locked || notice || error}
		<div class="space-y-2 border-b border-slate-200 bg-slate-50 px-3 py-2">
			{#if !canWrite}
				<Banner tone="info">Peran Anda hanya dapat melihat, mencetak, dan mengunduh surat.</Banner>
			{:else if status === "PENDING" && signDocumentId}
				<Banner tone={myActiveSlot ? "warning" : "info"}>
					{#if myActiveSlot}
						Giliran Anda untuk menandatangani surat ini (Tahap #{myActiveSlot.step_order}). Periksa pratinjau surat, lalu gunakan tombol Tanda tangani atau Tolak.
					{:else if hasDeclinedSigner}
						Proses tanda tangan dihentikan karena salah satu penanda tangan menolak.
					{:else if currentTurnSigner}
						Surat sedang dalam proses tanda tangan berurutan. Menunggu giliran tahap #{currentTurnSigner.step_order} ({currentTurnSigner.signer_name}).
					{:else}
						Surat sedang menunggu proses tanda tangan.
					{/if}
				</Banner>
			{:else if locked}
				<Banner tone="info">
					Surat berstatus {LETTER_STATUS_LABELS[status] ?? status} sehingga terkunci. Gunakan Buat revisi untuk menyusun versi baru dengan jejak revisi.
					<div class="mt-2 flex flex-wrap gap-2">
						<Button size="sm" icon="edit" onclick={() => cloneLetter("revise")}>Buat revisi</Button>
						<Button size="sm" icon="copy" onclick={() => cloneLetter("duplicate")}>Duplikasi</Button>
					</div>
				</Banner>
			{/if}
			{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
			{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
		</div>
	{/if}

	<!-- Mobile pane switch -->
	<div class="mx-3 mt-2 flex gap-1 rounded-lg border border-slate-200 bg-white p-1 xl:hidden" role="tablist" aria-label="Panel studio">
		{#each [["panel", "Panel"], ["editor", "Editor"], ["preview", "Pratinjau"]] as [k, lbl] (k)}
			<button
				type="button"
				role="tab"
				aria-selected={mobilePane === k}
				class="min-h-11 flex-1 rounded-md text-sm font-medium {mobilePane === k ? 'bg-teal-800 text-white' : 'text-slate-700'}"
				onclick={() => (mobilePane = k as typeof mobilePane)}
			>{lbl}</button>
		{/each}
	</div>

	<div class="grid min-h-0 flex-1 gap-3 p-3 {studioGridClass}">
		<!-- LEFT PANE -->
		<aside
			id="letter-left-panel"
			aria-label="Pustaka surat"
			class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-3 xl:h-full xl:overflow-y-auto {mobilePane === 'panel' ? '' : 'hidden'} {showLeftPanel ? 'xl:block' : 'xl:hidden'}"
		>
			<div class="grid grid-cols-4 gap-1" role="tablist" aria-label="Pustaka surat">
				{#each [["templat", "Templat"], ["kop", "Kop"], ["variabel", "Data"], ["ttd", "TTD"], ["qr", "QR"], ["aset", "Aset"], ["riwayat", "Riwayat"]] as [k, lbl] (k)}
					<button
						type="button"
						role="tab"
						aria-selected={leftTab === k}
						class="min-h-9 rounded-md px-1 text-[11px] font-medium {leftTab === k ? 'bg-teal-800 text-white' : 'bg-slate-50 text-slate-700 hover:bg-slate-100'}"
						onclick={() => (leftTab = k as typeof leftTab)}
					>{lbl}</button>
				{/each}
			</div>

			{#if leftTab === "templat"}
				<div class="space-y-2">
					<select class="{controlClass} h-9 text-xs" bind:value={templateFilterCat} aria-label="Filter kategori templat">
						<option value="ALL">Semua kategori</option>
						{#each LETTER_CATEGORIES as [v, l] (v)}<option value={v}>{l}</option>{/each}
					</select>
					{#if canWrite && !locked}
						{#if openTemplate && !letterId}
							<Button size="sm" full icon="check" loading={savingTemplate} onclick={() => void updateTemplate()}>Simpan ke templat "{openTemplate.name}"</Button>
						{/if}
						<Button size="sm" full icon="plus" onclick={openTemplateDialog}>Simpan sebagai templat baru</Button>
						<a class="block text-xs font-medium text-teal-800 underline" href={viewHref(code, "templat")}>Atur izin pengajuan dan status templat</a>
					{/if}
					<ul class="max-h-96 space-y-1.5 overflow-y-auto">
						{#each filteredTemplates as tpl (tpl.id)}
							<li class="rounded-lg border border-slate-200 p-2 text-xs">
								<div class="flex items-start justify-between gap-1">
									<button type="button" class="text-left font-semibold text-slate-900 hover:text-teal-800 disabled:cursor-default disabled:hover:text-slate-900" disabled={locked} onclick={() => applyTemplate(tpl)}>
										{tpl.is_favorite ? "★ " : ""}{tpl.name}
									</button>
									{#if canWrite}
										<div class="flex shrink-0 gap-0.5">
											<button type="button" class="rounded p-1 text-slate-500 hover:bg-slate-100" title="Favorit" aria-label="Favorit {tpl.name}" onclick={() => toggleTemplateFav(tpl)}>★</button>
											<button type="button" class="rounded p-1 text-slate-500 hover:bg-slate-100" title="Duplikasi" aria-label="Duplikasi {tpl.name}" onclick={() => duplicateTemplate(tpl)}><Icon name="copy" size={12} /></button>
											<button type="button" class="rounded p-1 text-red-600 hover:bg-red-50" title="Hapus" aria-label="Hapus {tpl.name}" onclick={() => deleteTemplate(tpl.id)}><Icon name="x" size={12} /></button>
										</div>
									{/if}
								</div>
								<div class="mt-0.5 text-[11px] text-slate-500">{categoryLabel(tpl.category)} · {tpl.classification_code}{tpl.is_default ? " · Bawaan" : ""}</div>
							</li>
						{:else}
							<li class="p-2 text-xs text-slate-500">Belum ada templat pada kategori ini.</li>
						{/each}
					</ul>
				</div>
			{:else if leftTab === "kop"}
				<div class="space-y-2">
					<p class="text-xs text-slate-600">Pilih kop surat tersimpan atau kelola detail kop di Kop &amp; cetak.</p>
					<label class="flex min-h-9 items-center gap-2 text-xs text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-800" bind:checked={design.show_letterhead} disabled={locked} onchange={pushUndo} />
						Tampilkan kop pada surat
					</label>
					<ul class="space-y-1.5">
						<li>
							<button type="button" class="w-full rounded-lg border px-2.5 py-2 text-left text-xs {!letterheadId ? 'border-teal-800 bg-teal-50 text-teal-900' : 'border-slate-200 hover:bg-slate-50'} disabled:cursor-default" disabled={locked} onclick={() => pickLetterhead("")}>
								Kop dari menu Kop &amp; cetak
							</button>
						</li>
						{#each letterheads as lh (lh.id)}
							<li>
								<button type="button" class="w-full rounded-lg border px-2.5 py-2 text-left text-xs {letterheadId === lh.id ? 'border-teal-800 bg-teal-50 text-teal-900' : 'border-slate-200 hover:bg-slate-50'} disabled:cursor-default" disabled={locked} onclick={() => pickLetterhead(lh.id)}>
									<div class="font-medium">{lh.name}</div>
									<div class="text-[11px] text-slate-500">{LETTERHEAD_MODE_LABELS[lh.mode] ?? lh.mode}{lh.is_default ? " · Bawaan" : ""}</div>
								</button>
							</li>
						{/each}
					</ul>
					<Button size="sm" full icon="settings" href="/print-settings">Kelola kop surat</Button>
				</div>
			{:else if leftTab === "variabel"}
				<div class="space-y-2">
					<p class="text-xs text-slate-600">Klik untuk menyisipkan ke isi surat. Isinya terisi sendiri dari data surat ini.</p>
					<div class="flex flex-col gap-1.5">
						{#each MERGE_FIELDS as f (f.key)}
							<button type="button" class="flex items-center justify-between rounded-md border border-slate-200 px-2.5 py-2 text-left text-xs hover:border-teal-700 hover:bg-teal-50 disabled:opacity-40" disabled={locked} onclick={() => insertText(`{${f.key}}`)}>
								<span class="font-medium text-slate-800">{f.label}</span>
								<code class="text-[10px] text-slate-500">{`{${f.key}}`}</code>
							</button>
						{/each}
					</div>
				</div>
			{:else if leftTab === "ttd"}
				<div class="space-y-2">
					<div class="flex items-center justify-between">
						<span class="text-xs font-semibold text-slate-800">Blok tanda tangan</span>
						<Button size="sm" icon="plus" disabled={locked} onclick={() => { signers = [...signers, newSignerBlock("Sekretaris", "", signers.length + 1)]; activeSignerIdx = signers.length - 1; inspectorTab = "ttd"; pushUndo(); }}>Tambah</Button>
					</div>
					<ul class="space-y-1.5">
						{#each signers as sg, idx (sg.id)}
							<li class="flex items-center gap-1 rounded-lg border p-2 text-xs {activeSignerIdx === idx ? 'border-teal-800 bg-teal-50' : 'border-slate-200'}">
								<button type="button" class="min-w-0 flex-1 text-left" onclick={() => { activeSignerIdx = idx; inspectorTab = "ttd"; }}>
									<div class="truncate font-medium text-slate-900">#{sg.step_order ?? idx + 1} · {sg.role_title || "Pejabat"}</div>
									<div class="truncate text-[11px] text-slate-600">{sg.full_name || "(belum diisi)"}</div>
									{#if sg.user_id}
										<div class="truncate text-[10px] text-teal-800">{userNameById(sg.user_id) || "Akun ditetapkan"}</div>
									{:else}
										<div class="truncate text-[10px] font-medium text-amber-700">Akun belum dipilih</div>
									{/if}
								</button>
								{#if !locked}
									<button type="button" class="rounded p-1 hover:bg-white" aria-label="Geser atas" onclick={() => moveSigner(idx, -1)}>↑</button>
									<button type="button" class="rounded p-1 hover:bg-white" aria-label="Geser bawah" onclick={() => moveSigner(idx, 1)}>↓</button>
									{#if signers.length > 1}
										<button type="button" class="rounded p-1 text-red-600 hover:bg-red-50" aria-label="Hapus penandatangan" onclick={() => { signers = signers.filter((_, i) => i !== idx).map((s, i) => ({ ...s, step_order: i + 1 })); activeSignerIdx = Math.max(0, idx - 1); pushUndo(); }}>×</button>
									{/if}
								{/if}
							</li>
						{/each}
					</ul>
					<hr class="border-slate-200" />
					<p class="text-xs font-semibold text-slate-800">Profil tersimpan</p>
					{#each signerProfiles as sp (sp.id)}
						<button type="button" class="w-full rounded-md border border-slate-200 px-2.5 py-1.5 text-left text-xs hover:bg-slate-50" disabled={locked} onclick={() => applySignerProfile(sp)}>
							<div class="font-medium">{sp.label}</div>
							<div class="text-[11px] text-slate-500">{sp.full_name} · {sp.role_title}</div>
						</button>
					{:else}
						<p class="text-xs text-slate-500">Belum ada profil penandatangan.</p>
					{/each}
				</div>
			{:else if leftTab === "qr"}
				<div class="space-y-2 text-xs">
					<p class="text-slate-600">Atur tampilan QR verifikasi publik. Tarik langsung blok QR pada pratinjau surat untuk memindahkannya ke mana saja.</p>
					<div class="rounded-md bg-slate-50 p-2 text-[11px] text-slate-700">
						Mode: <span class="font-semibold">{qrConfig.free_position ? `Posisi bebas (${qrConfig.x_mm ?? 0} mm, ${qrConfig.y_mm ?? 0} mm)` : `Otomatis di bawah (${qrConfig.position === "left" ? "kiri" : qrConfig.position === "center" ? "tengah" : "kanan"})`}</span>
					</div>
					<Button size="sm" full icon="settings" onclick={() => (inspectorTab = "qr")}>Buka pengaturan QR</Button>
					{#if verificationToken}
						<div class="rounded-md bg-slate-50 p-2 font-mono text-[10px] break-all text-slate-700">{verifyUrl}</div>
					{:else}
						<p class="text-[11px] text-slate-500">Simpan draf untuk mendapatkan URL verifikasi resmi.</p>
					{/if}
				</div>
			{:else if leftTab === "aset"}
				<div class="space-y-2">
					<select class="{controlClass} h-9 text-xs" bind:value={assetUploadKind} aria-label="Jenis aset">
						<option value="SIGNATURE">Tanda tangan (PNG transparan)</option>
						<option value="STAMP">Stempel organisasi</option>
						<option value="LOGO">Logo</option>
						<option value="QR_LOGO">Logo tengah QR</option>
						<option value="BODY_IMAGE">Gambar isi surat</option>
					</select>
					{#if canWrite}
						<label class="flex min-h-10 cursor-pointer items-center justify-center gap-1.5 rounded-md border border-dashed border-slate-300 bg-slate-50 px-2 text-xs font-medium text-slate-700 hover:bg-slate-100">
							<Icon name="upload" size={14} />
							Unggah PNG/JPG/WebP/SVG
							<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" onchange={(e) => uploadAssetFile(e, assetUploadKind)} />
						</label>
					{/if}
					<ul class="max-h-80 space-y-1.5 overflow-y-auto">
						{#each assets as asset (asset.id)}
							<li class="flex items-center gap-2 rounded-md border border-slate-200 p-1.5 text-xs">
								<img src={asset.data_url} alt={asset.name} class="size-9 shrink-0 rounded bg-slate-50 object-contain" />
								<div class="min-w-0 flex-1">
									<div class="truncate font-medium">{asset.name}</div>
									<div class="text-[10px] text-slate-500">{ASSET_KIND_LABELS[asset.kind] ?? asset.kind}</div>
									<div class="mt-0.5 flex flex-wrap gap-1">
										{#if asset.kind === "BODY_IMAGE"}
											<button type="button" class="text-[10px] font-medium text-teal-800 underline" disabled={locked} onclick={() => exec("insertHTML", `<img src="${asset.data_url}" alt="${asset.name}" width="260">`)}>Sisipkan</button>
										{:else if asset.kind === "SIGNATURE" && activeSigner}
											<button type="button" class="text-[10px] font-medium text-teal-800 underline" disabled={locked} onclick={() => updateSigner(activeSignerIdx, { signature_url: asset.data_url })}>Pakai TTD</button>
										{:else if asset.kind === "STAMP" && activeSigner}
											<button type="button" class="text-[10px] font-medium text-teal-800 underline" disabled={locked} onclick={() => updateSigner(activeSignerIdx, { stamp_url: asset.data_url })}>Pakai stempel</button>
										{:else if asset.kind === "QR_LOGO"}
											<button type="button" class="text-[10px] font-medium text-teal-800 underline" disabled={locked} onclick={() => { qrConfig = { ...qrConfig, logo_url: asset.data_url, error_correction: "H" }; pushUndo(); }}>Pakai di QR</button>
										{/if}
									</div>
								</div>
								{#if canWrite}
									<button type="button" class="rounded p-1 text-red-600 hover:bg-red-50" aria-label="Hapus {asset.name}" onclick={() => deleteAsset(asset.id)}>×</button>
								{/if}
							</li>
						{:else}
							<li class="p-2 text-xs text-slate-500">Belum ada aset tersimpan.</li>
						{/each}
					</ul>
				</div>
			{:else if leftTab === "riwayat"}
				<div class="space-y-2">
					<ul class="max-h-96 space-y-1.5 overflow-y-auto">
						{#each revisions as rev (rev.id)}
							<li class="rounded-md border border-slate-200 p-2 text-xs">
								<div class="flex items-center justify-between">
									<span class="font-semibold">Versi {rev.version_no}</span>
									<span class="text-[10px] text-slate-500">{new Date(rev.created_at).toLocaleString("id-ID", { dateStyle: "short", timeStyle: "short" })}</span>
								</div>
								<div class="truncate text-slate-600">{rev.change_note ?? rev.title}</div>
								{#if !locked && rev.version_no !== versionNo}
									<button type="button" class="mt-1 text-[11px] font-medium text-teal-800 underline" onclick={() => restoreRev(rev.id)}>Pulihkan versi ini</button>
								{/if}
							</li>
						{:else}
							<li class="p-2 text-xs text-slate-500">Riwayat muncul setelah surat disimpan.</li>
						{/each}
					</ul>
				</div>
			{/if}
		</aside>

		<!-- CENTER PANE: Editor + Live Preview -->
		<main class="min-w-0 space-y-3 xl:h-full xl:overflow-y-auto {mobilePane === 'panel' ? 'hidden' : ''} xl:block">
			<div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200 bg-white px-3 py-2">
				<div class="hidden gap-1 sm:flex" role="group" aria-label="Mode tampilan">
					{#each [["split", "Belah layar"], ["edit", "Editor saja"], ["preview", "Pratinjau saja"]] as [k, lbl] (k)}
						<button type="button" class="min-h-9 rounded-md px-2.5 text-xs font-medium {viewMode === k ? 'bg-teal-800 text-white' : 'text-slate-700 hover:bg-slate-100'}" onclick={() => (viewMode = k as typeof viewMode)}>{lbl}</button>
					{/each}
				</div>
				<div class="flex items-center gap-1 text-xs text-slate-700">
					<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100" aria-label="Perkecil" onclick={() => (zoom = Math.max(0.5, Math.round((zoom - 0.1) * 10) / 10))}>-</button>
					<span class="min-w-12 text-center font-medium">{Math.round(zoom * 100)}%</span>
					<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100" aria-label="Perbesar" onclick={() => (zoom = Math.min(1.6, Math.round((zoom + 0.1) * 10) / 10))}>+</button>
					<span class="ml-2 text-slate-500">{resolvedLayout.paper} · ±{pageCountEst} hal.</span>
				</div>
			</div>

			{#if overflowWarning}
				<Banner tone="warning">Isi surat cukup panjang dan mungkin meluap ke halaman berikutnya. Sisipkan Pemisah halaman agar tata letak tetap rapi.</Banner>
			{/if}

			<div class="grid gap-3 {viewMode === 'split' ? 'lg:grid-cols-2' : ''}">
				{#if viewMode !== "preview"}
					<section class="rounded-xl border border-slate-200 bg-white {mobilePane === 'preview' ? 'hidden xl:block' : ''}">
						<div class="flex flex-wrap items-center gap-1 border-b border-slate-200 p-1.5" role="toolbar" aria-label="Format teks">
							<button type="button" class="grid size-9 place-items-center rounded font-bold hover:bg-slate-100 disabled:opacity-40" title="Tebal" aria-label="Tebal" disabled={locked} onclick={() => exec("bold")}>B</button>
							<button type="button" class="grid size-9 place-items-center rounded italic hover:bg-slate-100 disabled:opacity-40" title="Miring" aria-label="Miring" disabled={locked} onclick={() => exec("italic")}>I</button>
							<button type="button" class="grid size-9 place-items-center rounded underline hover:bg-slate-100 disabled:opacity-40" title="Garis bawah" aria-label="Garis bawah" disabled={locked} onclick={() => exec("underline")}>U</button>
							<span class="mx-1 h-5 w-px bg-slate-200"></span>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Rata kiri" aria-label="Rata kiri" disabled={locked} onclick={() => exec("justifyLeft")}>{@render alignIcon("left")}</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Rata tengah" aria-label="Rata tengah" disabled={locked} onclick={() => exec("justifyCenter")}>{@render alignIcon("center")}</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Rata kanan" aria-label="Rata kanan" disabled={locked} onclick={() => exec("justifyRight")}>{@render alignIcon("right")}</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Rata penuh" aria-label="Rata penuh" disabled={locked} onclick={() => exec("justifyFull")}>{@render alignIcon("full")}</button>
							<span class="mx-1 h-5 w-px bg-slate-200"></span>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Daftar poin" aria-label="Daftar poin" disabled={locked} onclick={() => exec("insertUnorderedList")}><Icon name="list" size={14} /></button>
							<button type="button" class="grid size-9 place-items-center rounded text-xs font-semibold hover:bg-slate-100 disabled:opacity-40" title="Daftar bernomor" aria-label="Daftar bernomor" disabled={locked} onclick={() => exec("insertOrderedList")}>1.</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Indentasi kanan" aria-label="Indentasi kanan" disabled={locked} onclick={() => exec("indent")}>⇥</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Indentasi kiri" aria-label="Indentasi kiri" disabled={locked} onclick={() => exec("outdent")}>⇤</button>
							<button type="button" class="grid size-9 place-items-center rounded hover:bg-slate-100 disabled:opacity-40" title="Sisipkan tabel" aria-label="Sisipkan tabel" disabled={locked} onclick={insertTable}><Icon name="table" size={14} /></button>
							<button type="button" class="min-h-9 rounded px-2 text-[11px] font-medium hover:bg-slate-100 disabled:opacity-40" disabled={locked} onclick={insertPageBreak}>Halaman baru</button>
						</div>
						<div
							bind:this={editor}
							class="letter-editor min-h-[26rem] p-4 text-[14px] leading-relaxed text-slate-900 focus:outline-none"
							contenteditable={!locked}
							role="textbox"
							aria-multiline="true"
							aria-label="Isi surat"
							tabindex="0"
							oninput={onEditorInput}
						></div>
					</section>
				{/if}

					<!-- Stays mounted while only the editor is shown: the Cetak button prints this sheet. -->
					<div class="min-w-0 overflow-x-auto {viewMode === 'edit' ? 'hidden' : mobilePane === 'editor' ? 'hidden xl:block' : ''}">
						<PrintSheet
							layout={resolvedLayout}
							letterhead={design.show_letterhead}
							{zoom}
							{headerText}
							{footerText}
							showPageNumbers={design.show_page_numbers}
							pageNumberLabel="Halaman 1 dari {pageCountEst}"
							label="Pratinjau surat langsung"
						>
							<LetterDocument
								letter={{
									letter_number: letterNumber,
									title,
									recipient,
									recipient_role: recipientRole,
									recipient_address: recipientAddress,
									letter_date: letterDate,
									body,
									attachment,
									classification_code: classification,
								}}
								place={resolvedLayout.place}
								{institution}
								{signers}
								signerLayout={design.signer_layout}
								signerGapMm={design.signer_gap_mm}
								{qrConfig}
								{verifyUrl}
								qrDraggable={!locked}
								{contentWidthMm}
								{contentHeightMm}
								onQrMove={(x, y) => {
									qrConfig = { ...qrConfig, free_position: true, x_mm: x, y_mm: y };
								}}
								onQrMoveEnd={pushUndo}
							/>
						</PrintSheet>
					</div>
			</div>
		</main>

		<!-- RIGHT PANE: Contextual Inspector -->
		<aside
			id="letter-right-panel"
			aria-label="Properti surat"
			class="min-w-0 space-y-3 rounded-xl border border-slate-200 bg-white p-3 xl:h-full xl:overflow-y-auto {mobilePane === 'panel' ? '' : 'hidden'} {showRightPanel ? 'xl:block' : 'xl:hidden'}"
			oninput={pushUndo}
			onchange={tidyNumbers}
		>
			<div class="grid grid-cols-4 gap-1" role="tablist" aria-label="Properti surat">
				{#each [["dokumen", "Info"], ["halaman", "Kertas"], ["ttd", "TTD"], ["qr", "QR"]] as [k, lbl] (k)}
					<button
						type="button"
						role="tab"
						aria-selected={inspectorTab === k}
						class="min-h-9 rounded-md text-xs font-medium {inspectorTab === k ? 'bg-teal-800 text-white' : 'bg-slate-50 text-slate-700 hover:bg-slate-100'}"
						onclick={() => (inspectorTab = k as typeof inspectorTab)}
					>{lbl}</button>
				{/each}
			</div>

			{#if inspectorTab === "dokumen"}
				<div class="space-y-2.5">
					{#if letterId}
						<div class="text-sm"><span class={fieldLabelTextClass}>Nomor surat</span><span class="font-semibold text-slate-900">{letterNumber}</span></div>
					{:else}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Jenis surat</span>
							<select class={controlClass} bind:value={category} disabled={locked}>
								{#each LETTER_CATEGORIES as [v, l] (v)}<option value={v}>{l}</option>{/each}
							</select>
							<span class="mt-1 block text-[11px] text-slate-600">Menentukan format nomor surat.</span>
						</label>
						<label class="flex min-h-9 items-center gap-2 text-xs text-slate-700">
							<input type="checkbox" class="size-4 accent-teal-800" bind:checked={manualNumber} disabled={locked} />
							Isi nomor surat sendiri
						</label>
						{#if manualNumber}
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Nomor surat</span>
								<input class={controlClass} bind:value={letterNumber} maxlength="120" placeholder="mis. 015/HUMAS/UND/XII/2026" disabled={locked} />
							</label>
						{:else}
							<label class={fieldLabelClass}>
								<span class={fieldLabelTextClass}>Kode unit pada nomor (opsional)</span>
								<input class={controlClass} bind:value={unitCode} maxlength="20" placeholder="mis. HUMAS" disabled={locked} />
								<span class="mt-1 block text-[11px] text-slate-600">Nomor terbit otomatis saat draf disimpan. Kosongkan untuk memakai kode lembaga.</span>
							</label>
						{/if}
					{/if}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kode klasifikasi arsip (opsional)</span>
						<input class={controlClass} bind:value={classification} maxlength="20" placeholder="mis. UND atau 005" disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal surat</span>
						<input class={controlClass} type="date" bind:value={letterDate} disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Perihal</span>
						<input class={controlClass} bind:value={title} maxlength="200" placeholder="mis. Undangan rapat wali murid" disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Lampiran (opsional)</span>
						<input class={controlClass} bind:value={attachment} maxlength="120" placeholder="mis. 1 berkas" disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama penerima (Yth.)</span>
						<input class={controlClass} bind:value={recipient} maxlength="200" placeholder="Bapak/Ibu..." disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan penerima (opsional)</span>
						<input class={controlClass} bind:value={recipientRole} maxlength="160" placeholder="mis. Ketua Komite" disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Alamat penerima</span>
						<textarea class="{controlClass} py-1.5" rows="2" maxlength="500" bind:value={recipientAddress} placeholder="di Tempat" disabled={locked}></textarea>
					</label>
					{#if letterId && canWrite}
						<hr class="border-slate-200" />
						<div class="space-y-1.5">
							<p class="text-xs font-semibold text-slate-800">Status dokumen</p>
							<div class="flex flex-wrap gap-1.5">
								{#if status === "DRAFT"}<Button size="sm" onclick={() => changeStatus("PENDING")}>Minta persetujuan</Button><Button size="sm" onclick={() => changeStatus("FINAL")}>Tandai final</Button>{/if}
								{#if canApprove && (status === "PENDING" || status === "FINAL")}<Button size="sm" onclick={() => changeStatus("APPROVED")}>Setujui</Button>{/if}
								{#if canApprove && (status === "SIGNED" || status === "APPROVED" || status === "FINAL")}<Button size="sm" onclick={() => changeStatus("PUBLISHED")}>Terbitkan</Button>{/if}
								{#if status !== "CANCELLED" && status !== "REVOKED" && !signDocumentId}
									<Button size="sm" onclick={() => (cancelDialog = true)}>Batalkan</Button>
								{/if}
							</div>
						</div>
					{/if}
				</div>
			{:else if inspectorTab === "halaman"}
				<div class="space-y-2.5">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Ukuran kertas</span>
						<select class={controlClass} bind:value={design.paper} disabled={locked}>
							{#each Object.entries(PAPERS).filter(([k]) => k !== "CR80") as [k, info] (k)}
								<option value={k}>{info.label}</option>
							{/each}
						</select>
					</label>
					{#if design.paper === "CUSTOM"}
						<div class="grid grid-cols-2 gap-2">
							<label class={fieldLabelClass}><span class="text-xs text-slate-600">Lebar (mm)</span><input class={controlClass} type="number" min="80" max="600" bind:value={design.custom_width_mm} disabled={locked} /></label>
							<label class={fieldLabelClass}><span class="text-xs text-slate-600">Tinggi (mm)</span><input class={controlClass} type="number" min="80" max="600" bind:value={design.custom_height_mm} disabled={locked} /></label>
						</div>
					{/if}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Orientasi</span>
						<select class={controlClass} bind:value={design.orientation} disabled={locked}>
							<option value="portrait">Potret (tegak)</option>
							<option value="landscape">Lanskap (mendatar)</option>
						</select>
					</label>
					<div class="grid grid-cols-2 gap-2">
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Margin atas (mm)</span><input class={controlClass} type="number" min="0" max="50" bind:value={design.margin_mm.top} disabled={locked} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Margin kanan (mm)</span><input class={controlClass} type="number" min="0" max="50" bind:value={design.margin_mm.right} disabled={locked} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Margin bawah (mm)</span><input class={controlClass} type="number" min="0" max="50" bind:value={design.margin_mm.bottom} disabled={locked} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Margin kiri (mm)</span><input class={controlClass} type="number" min="0" max="50" bind:value={design.margin_mm.left} disabled={locked} /></label>
					</div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis huruf</span>
						<select class={controlClass} bind:value={design.font_family} disabled={locked}>
							{#each Object.entries(FONTS) as [k, f] (k)}<option value={k as FontKey}>{f.label}</option>{/each}
						</select>
					</label>
					<div class="grid grid-cols-2 gap-2">
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Ukuran (pt)</span><input class={controlClass} type="number" min="8" max="16" step="0.5" bind:value={design.font_size_pt} disabled={locked} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Spasi baris</span><input class={controlClass} type="number" min="1" max="2.5" step="0.05" bind:value={design.line_height} disabled={locked} /></label>
					</div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kota penetapan</span>
						<input class={controlClass} bind:value={design.place} maxlength="80" placeholder={baseProfile.place || "mis. Jombang"} disabled={locked} />
						<span class="mt-1 block text-[11px] text-slate-600">Tampil sebelum tanggal surat.{baseProfile.place ? ` Kosongkan untuk memakai ${baseProfile.place}.` : ""}</span>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Teks atas tiap halaman (opsional)</span>
						<input class={controlClass} bind:value={headerText} maxlength="1000" placeholder="mis. Dokumen internal" disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Teks bawah tiap halaman (opsional)</span>
						<input class={controlClass} bind:value={footerText} maxlength="1000" placeholder="mis. Dicetak dari Edutren" disabled={locked} />
					</label>
					<label class="flex min-h-9 items-center gap-2 text-xs text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-800" bind:checked={design.show_page_numbers} disabled={locked} onchange={pushUndo} />
						Nomor halaman otomatis
					</label>
				</div>
			{:else if inspectorTab === "ttd" && activeSigner}
				<div class="space-y-2.5">
					{#if signersStatus.length > 0}
						<div class="space-y-2 rounded-lg border border-slate-200 bg-slate-50 p-2.5 text-xs">
							<div class="font-semibold text-slate-900">Status penandatangan</div>
							<ul class="divide-y divide-slate-200/80">
								{#each signersStatus as s (s.id)}
									<li class="space-y-1.5 py-2 first:pt-0 last:pb-0">
										<div class="flex items-start justify-between gap-2">
											<div class="min-w-0">
												<div class="truncate font-semibold text-slate-900">#{s.step_order} · {s.signer_name}</div>
												{#if s.signer_role}<div class="truncate text-[11px] text-slate-600">{s.signer_role}</div>{/if}
												{#if s.signed_at}<div class="text-[10px] text-slate-500">{dateTimeShortId(s.signed_at)}</div>{/if}
												{#if s.note}<div class="text-[10px] text-slate-600">Catatan: {s.note}</div>{/if}
											</div>
											<StatusBadge value={s.status} />
										</div>
										{#if canActOnSigner(s)}
											<div class="flex flex-wrap gap-1.5">
												<Button size="sm" variant="primary" disabled={saving} onclick={() => void processMySignSlot(s.id, "SIGNED")}>Tanda tangani</Button>
												<Button size="sm" variant="danger" disabled={saving} onclick={() => { declineTargetId = s.id; declineNote = ""; declineDialog = true; }}>Tolak</Button>
											</div>
										{:else if s.status === "PENDING"}
											<div class="text-[11px] text-slate-600">
												{hasDeclinedSigner
													? "Dihentikan karena penolakan"
													: minPendingStep !== null && s.step_order > minPendingStep
														? `Menunggu tahap #${minPendingStep}`
														: `Menunggu ${s.signer_name}`}
											</div>
										{/if}
									</li>
								{/each}
							</ul>
						</div>
					{/if}
					<div class="grid grid-cols-[minmax(0,1.4fr)_minmax(0,0.8fr)] gap-2">
						<label class={fieldLabelClass}>
							<span class="text-xs text-slate-600">Tata letak</span>
							<select class={controlClass} bind:value={design.signer_layout} disabled={locked}>
								<option value="side_by_side">Berdampingan</option>
								<option value="stacked">Bertumpuk</option>
							</select>
						</label>
						<label class={fieldLabelClass}>
							<span class="text-xs text-slate-600">Jarak (mm)</span>
							<input class={controlClass} type="number" min="2" max="40" bind:value={design.signer_gap_mm} disabled={locked} />
						</label>
					</div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Akun penanda tangan</span>
						<select
							class={controlClass}
							value={activeSigner.user_id ?? ""}
							disabled={locked}
							onchange={(e) => {
								const uid = e.currentTarget.value;
								const found = workspaceUsers.find((u) => u.id === uid);
								// A name that came from the earlier account follows the new one.
								const typed = activeSigner.full_name.trim();
								const follows = !typed || typed === userNameById(activeSigner.user_id);
								updateSigner(activeSignerIdx, {
									user_id: uid,
									...(found && follows ? { full_name: found.label } : {}),
								});
							}}
						>
							<option value="">Pilih akun pengguna...</option>
							{#each workspaceUsers as u (u.id)}
								<option value={u.id}>{u.label}{u.hint ? ` (${u.hint})` : ""}</option>
							{/each}
						</select>
						<span class="text-[11px] text-slate-500">Hanya akun yang dipilih yang dapat memproses tanda tangan ini.</span>
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Giliran tanda tangan</span>
						<input
							class={controlClass}
							type="number"
							min="1"
							value={activeSigner.step_order ?? activeSignerIdx + 1}
							disabled={locked}
							oninput={(e) => updateSigner(activeSignerIdx, { step_order: Math.max(1, Math.round(Number(e.currentTarget.value)) || 1) })}
						/>
						<span class="text-[11px] text-slate-500">Giliran dengan nomor sama boleh menandatangani bersamaan.</span>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kalimat di atas jabatan (opsional)</span>
						<input class={controlClass} list="signer-openings" maxlength="80" placeholder="mis. Hormat kami," value={activeSigner.opening_phrase} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { opening_phrase: e.currentTarget.value })} />
						<datalist id="signer-openings">{#each OPENING_PHRASE_PRESETS as p (p)}<option value={p}></option>{/each}</datalist>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan</span>
						<input class={controlClass} value={activeSigner.role_title} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { role_title: e.currentTarget.value })} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama lengkap</span>
						<input class={controlClass} value={activeSigner.full_name} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { full_name: e.currentTarget.value })} />
					</label>
					<div class="grid grid-cols-2 gap-2">
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Jenis nomor</span><input class={controlClass} value={activeSigner.identity_label} placeholder="NIP/NIY/NIK" disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { identity_label: e.currentTarget.value })} /></label>
						<label class={fieldLabelClass}><span class="text-xs text-slate-600">Nomor (opsional)</span><input class={controlClass} value={activeSigner.identity_number} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { identity_number: e.currentTarget.value })} /></label>
					</div>
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Pangkat / golongan (opsional)</span><input class={controlClass} value={activeSigner.rank_title} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { rank_title: e.currentTarget.value })} /></label>
					<label class={fieldLabelClass}><span class="text-xs text-slate-600">Keterangan di bawah nama (opsional)</span><input class={controlClass} value={activeSigner.extra_info} disabled={locked} oninput={(e) => updateSigner(activeSignerIdx, { extra_info: e.currentTarget.value })} /></label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Letak tanda tangan</span>
						<select class={controlClass} value={activeSigner.align} disabled={locked} onchange={(e) => updateSigner(activeSignerIdx, { align: e.currentTarget.value as SignerBlock["align"] })}>
							<option value="left">Kiri</option>
							<option value="center">Tengah</option>
							<option value="right">Kanan</option>
						</select>
					</label>
					<div class="space-y-1.5 rounded-lg bg-slate-50 p-2 text-xs">
						<div class="font-medium text-slate-800">Tanda tangan (PNG transparan)</div>
						<label class="flex min-h-9 cursor-pointer items-center justify-center rounded border border-dashed border-slate-300 bg-white px-2 hover:bg-slate-50">
							Unggah TTD
							<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" disabled={locked} onchange={(e) => uploadAssetFile(e, "SIGNATURE", (url) => updateSigner(activeSignerIdx, { signature_url: url }))} />
						</label>
						{#if activeSigner.signature_url}
							<div class="flex items-center justify-between gap-2">
								<label class="flex-1 text-[11px]">Tinggi (mm) <input class="ml-1 w-14 rounded border border-slate-300 px-1 py-0.5" type="number" min="8" max="45" disabled={locked} value={activeSigner.signature_height_mm} oninput={(e) => updateSigner(activeSignerIdx, { signature_height_mm: Number(e.currentTarget.value) })} /></label>
								<button type="button" class="text-[11px] text-red-700 underline" disabled={locked} onclick={() => updateSigner(activeSignerIdx, { signature_url: "" })}>Hapus</button>
							</div>
						{/if}
					</div>
					<div class="space-y-1.5 rounded-lg bg-slate-50 p-2 text-xs">
						<div class="font-medium text-slate-800">Stempel organisasi</div>
						<label class="flex min-h-9 cursor-pointer items-center justify-center rounded border border-dashed border-slate-300 bg-white px-2 hover:bg-slate-50">
							Unggah stempel
							<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" disabled={locked} onchange={(e) => uploadAssetFile(e, "STAMP", (url) => updateSigner(activeSignerIdx, { stamp_url: url }))} />
						</label>
						{#if activeSigner.stamp_url}
							<div class="grid grid-cols-3 gap-1 text-[10px]">
								<label>Ukuran (mm) <input class="w-full rounded border px-1 py-0.5" type="number" min="10" max="50" disabled={locked} value={activeSigner.stamp_size_mm} oninput={(e) => updateSigner(activeSignerIdx, { stamp_size_mm: Number(e.currentTarget.value) })} /></label>
								<label>Geser kanan (mm) <input class="w-full rounded border px-1 py-0.5" type="number" disabled={locked} min="-40" max="40" value={activeSigner.stamp_offset_x_mm} oninput={(e) => updateSigner(activeSignerIdx, { stamp_offset_x_mm: Number(e.currentTarget.value) || 0 })} /></label>
								<label>Geser bawah (mm) <input class="w-full rounded border px-1 py-0.5" type="number" disabled={locked} min="-30" max="30" value={activeSigner.stamp_offset_y_mm} oninput={(e) => updateSigner(activeSignerIdx, { stamp_offset_y_mm: Number(e.currentTarget.value) || 0 })} /></label>
							</div>
							<button type="button" class="text-[11px] text-red-700 underline" disabled={locked} onclick={() => updateSigner(activeSignerIdx, { stamp_url: "" })}>Hapus stempel</button>
						{/if}
					</div>
					{#if canWrite}
						<div class="space-y-1">
							<p class="text-xs font-medium text-slate-800">Simpan untuk surat berikutnya</p>
							<div class="flex gap-1">
								<input class="{controlClass} h-9 flex-1 text-xs" maxlength="120" aria-label="Nama profil penandatangan" placeholder="mis. Kepala sekolah 2026" bind:value={signerProfileLabel} />
								<Button size="sm" reason={signerProfileLabel.trim() ? null : "Isi nama profil dulu"} onclick={saveCurrentSignerProfile}>Simpan</Button>
							</div>
						</div>
					{/if}
				</div>
			{:else if inspectorTab === "qr"}
				<div class="space-y-2.5">
					<label class="flex min-h-9 items-center gap-2 text-xs text-slate-800">
						<input type="checkbox" class="size-4 accent-teal-800" bind:checked={qrConfig.show} disabled={locked} onchange={pushUndo} />
						Tampilkan kode QR verifikasi
					</label>
					<div class="rounded-lg border border-slate-200 bg-slate-50 p-2.5 text-xs text-slate-700">
						<div class="font-medium text-slate-900">
							Mode posisi: {qrConfig.free_position ? "Posisi bebas" : "Otomatis di bawah"}
						</div>
						<p class="mt-0.5 text-[11px] text-slate-600">
							Tarik langsung blok QR pada pratinjau surat untuk memindahkannya ke mana saja.
						</p>
						{#if qrConfig.free_position}
							<div class="mt-2 grid grid-cols-2 gap-2">
								<label class={fieldLabelClass}>
									<span class="text-[11px] text-slate-600">Dari kiri (mm)</span>
									<input
										class={controlClass}
										type="number"
										min="0"
										max={Math.max(0, Math.round(contentWidthMm - qrConfig.size_mm))}
										step="0.5"
										value={qrConfig.x_mm ?? 0}
										disabled={locked}
										oninput={(e) => {
											qrConfig = { ...qrConfig, free_position: true, x_mm: Math.max(0, Number(e.currentTarget.value) || 0) };
											pushUndo();
										}}
									/>
								</label>
								<label class={fieldLabelClass}>
									<span class="text-[11px] text-slate-600">Dari atas (mm)</span>
									<input
										class={controlClass}
										type="number"
										min="0"
										max={Math.max(0, Math.round(contentHeightMm - qrConfig.size_mm))}
										step="0.5"
										value={qrConfig.y_mm ?? 0}
										disabled={locked}
										oninput={(e) => {
											qrConfig = { ...qrConfig, free_position: true, y_mm: Math.max(0, Number(e.currentTarget.value) || 0) };
											pushUndo();
										}}
									/>
								</label>
							</div>
							{#if !locked}
								<Button size="sm" full class="mt-2" onclick={() => { qrConfig = { ...qrConfig, free_position: false, x_mm: 0, y_mm: 0 }; pushUndo(); }}>
									Kembalikan ke bawah
								</Button>
							{/if}
						{/if}
					</div>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Ukuran QR (mm)</span>
						<input class={controlClass} type="number" min="14" max="55" bind:value={qrConfig.size_mm} disabled={locked} onchange={pushUndo} />
					</label>
					{#if !qrConfig.free_position}
						<label class={fieldLabelClass}>
							<span class="text-xs text-slate-600">Posisi QR otomatis</span>
							<select class={controlClass} bind:value={qrConfig.position} disabled={locked} onchange={pushUndo}>
								<option value="left">Kiri</option>
								<option value="center">Tengah</option>
								<option value="right">Kanan</option>
							</select>
						</label>
					{/if}
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Ketahanan QR bila rusak</span>
						<select class={controlClass} bind:value={qrConfig.error_correction} disabled={locked}>
							<option value="L">Rendah (7%)</option>
							<option value="M">Sedang (15%)</option>
							<option value="Q">Tinggi (25%)</option>
							<option value="H">Tertinggi (30%), untuk QR berlogo</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Warna QR</span>
						<input class="h-10 w-full cursor-pointer rounded-md border border-slate-300 bg-white" type="color" bind:value={qrConfig.color} disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class="text-xs text-slate-600">Tulisan di bawah QR (opsional)</span>
						<input class={controlClass} bind:value={qrConfig.label} maxlength="80" disabled={locked} />
					</label>
					<label class="flex min-h-9 cursor-pointer items-center justify-center rounded-md border border-dashed border-slate-300 bg-slate-50 px-2 text-xs font-medium text-slate-700 hover:bg-slate-100">
						Unggah logo tengah QR
						<input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" class="sr-only" disabled={locked} onchange={(e) => uploadAssetFile(e, "QR_LOGO", (url) => { qrConfig = { ...qrConfig, logo_url: url, error_correction: "H" }; pushUndo(); })} />
					</label>
					{#if qrConfig.logo_url}
						<button type="button" class="text-xs text-red-700 underline" disabled={locked} onclick={() => { qrConfig = { ...qrConfig, logo_url: "" }; pushUndo(); }}>Hapus logo QR</button>
					{/if}
				</div>
			{/if}
		</aside>
	</div>
</div>

<Dialog open={templateDialog} title="Simpan sebagai templat surat" description="Menyimpan isi, desain halaman, kop, penandatangan, dan konfigurasi QR." onClose={() => (templateDialog = false)}>
	<div class="space-y-3">
		<label class={fieldLabelClass}><span class={fieldLabelTextClass}>Nama templat</span><input class={controlClass} maxlength="160" bind:value={tplName} /></label>
		<label class={fieldLabelClass}><span class={fieldLabelTextClass}>Deskripsi (opsional)</span><input class={controlClass} maxlength="300" bind:value={tplDesc} /></label>
		<div class="grid grid-cols-2 gap-3">
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Jenis surat</span>
				<select class={controlClass} bind:value={category}>
					{#each LETTER_CATEGORIES as [v, l] (v)}<option value={v}>{l}</option>{/each}
				</select>
			</label>
			<label class={fieldLabelClass}><span class={fieldLabelTextClass}>Jabatan penandatangan</span><input class={controlClass} maxlength="100" bind:value={tplSignerRole} /></label>
		</div>
		<label class="flex min-h-9 items-center gap-2 text-sm text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={tplFavorite} /> Tandai favorit</label>
		<label class="flex min-h-9 items-center gap-2 text-sm text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={tplDefault} /> Pakai otomatis untuk surat baru</label>
		<label class="flex min-h-9 items-center gap-2 text-sm text-slate-800"><input type="checkbox" class="size-4 accent-teal-800" bind:checked={tplRequestable} /> Boleh diajukan siswa, wali, dan guru dari portal</label>
		{#if tplError}<Banner tone="danger">{tplError}</Banner>{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => (templateDialog = false)}>Batal</Button>
		<Button variant="primary" icon="check" onclick={saveTemplate}>Simpan templat</Button>
	{/snippet}
</Dialog>

<Dialog open={cancelDialog} title="Batalkan surat" description="Surat yang dibatalkan tercatat pada jejak audit dan tidak dapat ditandatangani." onClose={() => (cancelDialog = false)}>
	<label class={fieldLabelClass}>
		<span class={fieldLabelTextClass}>Alasan pembatalan</span>
		<textarea class="{controlClass} py-2" rows="3" bind:value={cancelReason} placeholder="Tuliskan alasan pembatalan..."></textarea>
	</label>
	{#snippet footer()}
		<Button onclick={() => (cancelDialog = false)}>Tutup</Button>
		<Button variant="danger" onclick={() => changeStatus("CANCELLED", cancelReason)} disabled={!cancelReason.trim()}>Batalkan surat</Button>
	{/snippet}
</Dialog>

<Dialog open={declineDialog} title="Tolak tanda tangan" description="Proses tanda tangan surat akan dihentikan dan status surat berubah menjadi dibatalkan." onClose={() => (declineDialog = false)}>
	<label class={fieldLabelClass}>
		<span class={fieldLabelTextClass}>Alasan penolakan</span>
		<textarea class="{controlClass} py-2" rows="3" bind:value={declineNote} placeholder="Tuliskan alasan penolakan..."></textarea>
	</label>
	{#snippet footer()}
		<Button onclick={() => (declineDialog = false)}>Tutup</Button>
		<Button
			variant="danger"
			loading={saving}
			disabled={!declineNote.trim() || !declineTargetId}
			onclick={() => declineTargetId && void processMySignSlot(declineTargetId, "DECLINED", declineNote)}
		>
			Tolak surat
		</Button>
	{/snippet}
</Dialog>

<Dialog open={bulkDialog} title="Surat massal" description="Satu baris per penerima, dipisah titik koma: nama; jabatan; alamat. Tiap baris menjadi satu draf bernomor otomatis dari templat {openTemplate?.name ?? 'terpilih'}." onClose={() => (bulkDialog = false)}>
	<div class="space-y-3">
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Daftar penerima</span>
			<textarea class="{controlClass} py-2 font-mono text-xs" rows="6" bind:value={bulkText} placeholder="Budi Santoso, S.Pd.; Wali Kelas VII A; Jakarta&#10;Siti Aminah; Wali Kelas VII B; Bogor"></textarea>
		</label>
		{#if bulkError}<Banner tone="danger">{bulkError}</Banner>{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => (bulkDialog = false)}>Batal</Button>
		<Button variant="primary" icon="check" loading={bulkBusy} onclick={runBulkMerge}>Buat draf massal</Button>
	{/snippet}
</Dialog>

<style>
	.letter-editor :global(p) {
		margin: 0 0 0.6em;
	}
	.letter-editor :global(ul) {
		list-style: disc;
		padding-left: 1.4em;
	}
	.letter-editor :global(ol) {
		list-style: decimal;
		padding-left: 1.4em;
	}
	.letter-editor :global(h4) {
		font-weight: 700;
	}
	.letter-editor :global(td) {
		border: 1px dashed #cbd5e1;
		padding: 0.2em 0.4em;
		min-width: 3em;
	}
	.letter-editor :global(img) {
		max-width: 100%;
		height: auto;
	}
	.letter-editor:empty::before {
		content: "Tulis isi surat di sini...";
		color: #6b7280;
	}
</style>
