<script lang="ts">
// Print & export panel under a saved letter's details: renders using DB letterhead,
// signers, QR verification config, and provides PDF/DOCX downloads, revise, and duplicate.
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { session } from "#lib";
import { viewHref } from "../../../app/viewSlugs";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import {
	defaultProfile,
	type Letterhead,
	normalizeProfile,
	type PrintProfile,
	resolveLayout,
} from "../../../print/profile";
import { dateTimeShortId } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { Banner, Button, StatusBadge } from "../../../shared/ui/index";
import { fillMergeText } from "../../../print/sanitize";
import LetterDocument from "./LetterDocument.svelte";
import { letterFields } from "./letterFields";
import {
	defaultDesign,
	defaultQrConfig,
	type LetterDesign,
	type LetterheadRecord,
	type LetterQrConfig,
	type LetterRecord,
	LETTER_STATUS_LABELS,
	normalizeSigners,
	type SignerBlock,
	type SignerStatusRecord,
} from "./LetterStudioTypes";
import { loadLetterMeta } from "./meta";

const { code, row }: { code: string; viewKey: string; row: Row } = $props();

let profile = $state<PrintProfile>(defaultProfile());
let letter = $state<LetterRecord | null>(null);
let letterheads = $state<LetterheadRecord[]>([]);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let busy = $state(false);
let legacySignerName = $state("");
let legacySignerRole = $state("");
let legacyAttachment = $state("");

const design = $derived<LetterDesign>({
	...defaultDesign(),
	...(letter?.design_json ?? {}),
	margin_mm: {
		...defaultDesign().margin_mm,
		...(letter?.design_json?.margin_mm ?? {}),
	},
});
const qrConfig = $derived<LetterQrConfig>({
	...defaultQrConfig(),
	...(letter?.qr_config_json ?? {}),
});
const signers = $derived<SignerBlock[]>(normalizeSigners(letter?.signers_json));
const letterView = $derived({
	letter_number: letter?.letter_number ?? String(row.letter_number ?? ""),
	title: letter?.title ?? String(row.title ?? ""),
	recipient: letter?.recipient ?? (row.recipient ? String(row.recipient) : ""),
	recipient_role: letter?.recipient_role ?? "",
	recipient_address: letter?.recipient_address ?? "",
	letter_date: letter?.letter_date ?? String(row.created_at ?? "").slice(0, 10),
	body: letter?.body ?? String(row.body ?? ""),
	attachment: letter?.attachment ?? legacyAttachment,
	classification_code: letter?.classification_code ?? "",
});
const institution = $derived(session.activeContext?.workspace_name ?? "");
const pageFields = $derived(
	letterFields(letterView, institution, signers[0]?.full_name ?? legacySignerName),
);
const activeLetterhead = $derived.by<LetterheadRecord | null>(() => {
	const id = letter?.letterhead_id;
	if (id) return letterheads.find((lh) => lh.id === id) ?? null;
	return letterheads.find((lh) => lh.is_default) ?? null;
});
const layout = $derived.by(() => {
	const base: PrintProfile = {
		...profile,
		paper: design.paper,
		custom_width_mm: design.custom_width_mm,
		custom_height_mm: design.custom_height_mm,
		orientation: design.orientation,
		margin_mm: design.margin_mm,
		font_family: design.font_family,
		font_size_pt: design.font_size_pt,
		line_height: design.line_height,
		place: design.place || profile.place,
		letterhead: activeLetterhead
			? (normalizeProfile(
					{ ...profile, letterhead: activeLetterhead.config_json },
					session.activeContext?.workspace_name ?? "",
				).letterhead)
			: profile.letterhead,
	};
	return resolveLayout(base, "letters");
});
const verifyUrl = $derived(
	letter?.verification_token
		? `${window.location.origin}/verify/token/${letter.verification_token}`
		: "",
);
const signersStatus = $derived<SignerStatusRecord[]>(
	letter?.signers_status ?? [],
);
const currentUserId = $derived(session.userId ?? null);
const hasDeclinedSigner = $derived(
	signersStatus.some((s) => s.status === "DECLINED"),
);
const minPendingStep = $derived.by(() => {
	const pending = signersStatus.filter((s) => s.status === "PENDING");
	return pending.length ? Math.min(...pending.map((s) => s.step_order)) : null;
});
function canSignSlot(s: SignerStatusRecord): boolean {
	if (s.status !== "PENDING" || hasDeclinedSigner) return false;
	if (minPendingStep !== null && s.step_order > minPendingStep) return false;
	return s.signer_user_id === currentUserId;
}
async function processSlot(signerId: string, decision: "SIGNED" | "DECLINED") {
	if (!letter?.sign_document_id) return;
	busy = true;
	error = null;
	try {
		await session.client.apiWrite(
			`/sign/${encodeURIComponent(letter.sign_document_id)}/sign`,
			{
				method: "POST",
				body: JSON.stringify({ signer_id: signerId, decision }),
			},
		);
		letter = await session.client.api<LetterRecord>(
			`/letters/${encodeURIComponent(letter.id)}`,
		);
		notice =
			decision === "SIGNED"
				? "Tanda tangan Anda berhasil dicatat."
				: "Penolakan tanda tangan berhasil dicatat.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memproses tanda tangan.";
	} finally {
		busy = false;
	}
}
const statusValue = $derived(letter?.status ?? String(row.status ?? "DRAFT"));
const statusLabel = $derived(LETTER_STATUS_LABELS[statusValue] ?? statusValue);
const isDraft = $derived(statusValue === "DRAFT" && !letter?.sign_document_id && !row.sign_document_id);
const docxLocked = $derived(
	Boolean(letter?.sign_document_id || row.sign_document_id) ||
		["SIGNED", "PUBLISHED", "REVOKED"].includes(statusValue),
);

onMount(async () => {
	const workspace = session.activeContext?.id ?? "";
	const meta = loadLetterMeta(workspace, String(row.id));
	legacySignerName = meta.signerName ?? "";
	legacyAttachment = meta.attachment ?? "";
	legacySignerRole = meta.signerRole ?? "";
	try {
		const [loadedProfile, loadedLetter, lhRes] = await Promise.all([
			loadPrintProfile(),
			session.client.api<LetterRecord>(`/letters/${encodeURIComponent(String(row.id))}`),
			session.client
				.api<LetterheadRecord[]>("/letters/letterheads")
				.catch(() => [] as LetterheadRecord[]),
		]);
		profile = loadedProfile;
		letter = loadedLetter;
		letterheads = lhRes ?? [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat detail surat.";
	}
});

async function downloadBinary(kind: "pdf" | "docx") {
	if (!letter) return;
	busy = true;
	error = null;
	try {
		const blob =
			kind === "pdf"
				? await session.client.downloadLetterPdf(letter.id)
				: await session.client.downloadLetterDocx(letter.id);
		const url = URL.createObjectURL(blob);
		const a = document.createElement("a");
		a.href = url;
		a.download = `${letter.letter_number.replace(/[^a-zA-Z0-9_-]+/g, "-") || "surat"}.${kind}`;
		a.click();
		URL.revokeObjectURL(url);
	} catch (e) {
		error = e instanceof Error ? e.message : `Gagal mengunduh ${kind.toUpperCase()}.`;
	} finally {
		busy = false;
	}
}

async function cloneAction(mode: "revise" | "duplicate") {
	if (!letter) return;
	busy = true;
	error = null;
	try {
		const res = await session.client.apiWrite<LetterRecord>(
			`/letters/${encodeURIComponent(letter.id)}/${mode}`,
			{ method: "POST", body: JSON.stringify({}) },
		);
		notice = mode === "revise"
			? `Revisi baru dibuat dengan nomor ${res.data.letter_number}.`
			: `Surat diduplikasi dengan nomor ${res.data.letter_number}.`;
		await goto(`${viewHref(code, "editor")}?id=${encodeURIComponent(res.data.id)}`);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memproses surat.";
	} finally {
		busy = false;
	}
}

async function copyVerifyLink() {
	if (!verifyUrl) return;
	try {
		await navigator.clipboard.writeText(verifyUrl);
		notice = "Tautan verifikasi QR disalin.";
	} catch {
		notice = verifyUrl;
	}
}
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">
				Pratinjau &amp; ekspor surat
				<span class="ml-2 rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-700">{statusLabel}</span>
			</h2>
			<p class="text-sm text-slate-600">
				Versi {letter?.version_no ?? 1} · {design.paper} · {design.orientation === "landscape" ? "Mendatar" : "Tegak"}
				{#if letter?.cancellation_reason}
					· Alasan pembatalan: {letter.cancellation_reason}
				{/if}
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			{#if isDraft}
				<Button icon="edit" href={`${viewHref(code, "editor")}?id=${encodeURIComponent(String(row.id))}`}>Ubah di studio</Button>
			{:else}
				<Button icon="edit" onclick={() => cloneAction("revise")} disabled={busy}>Buat revisi</Button>
			{/if}
			<Button icon="copy" onclick={() => cloneAction("duplicate")} disabled={busy}>Duplikasi</Button>
			<Button icon="download" onclick={() => downloadBinary("pdf")} disabled={busy}>PDF</Button>
			{#if !docxLocked}
				<Button icon="file-text" onclick={() => downloadBinary("docx")} disabled={busy}>DOCX</Button>
			{/if}
			{#if verifyUrl}
				<Button icon="shield-check" onclick={copyVerifyLink}>Salin QR URL</Button>
			{/if}
			<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>

	{#if docxLocked}
		<p class="text-xs text-slate-600">Surat yang sudah diajukan atau ditandatangani hanya dapat diunduh sebagai PDF agar segel dan QR verifikasi tetap sah.</p>
	{/if}
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if signersStatus.length > 0}
		<div class="rounded-lg border border-slate-200 bg-slate-50/70 p-3">
			<p class="mb-2 text-xs font-semibold text-slate-800">Status penandatangan</p>
			<ul class="divide-y divide-slate-200/70">
				{#each signersStatus as s (s.id)}
					<li class="flex flex-wrap items-center justify-between gap-2 py-2 text-xs first:pt-0 last:pb-0">
						<div>
							<span class="font-semibold text-slate-900">#{s.step_order} · {s.signer_name}</span>
							{#if s.signer_role}<span class="text-slate-600"> ({s.signer_role})</span>{/if}
							{#if s.signed_at}<span class="ml-2 text-slate-500">{dateTimeShortId(s.signed_at)}</span>{/if}
						</div>
						<div class="flex flex-wrap items-center gap-2">
							<StatusBadge value={s.status} />
							{#if canSignSlot(s)}
								<Button size="sm" variant="primary" disabled={busy} onclick={() => void processSlot(s.id, "SIGNED")}>Tanda tangani</Button>
								<Button size="sm" variant="danger" disabled={busy} onclick={() => void processSlot(s.id, "DECLINED")}>Tolak</Button>
							{:else if s.status === "PENDING"}
								<span class="text-[11px] text-slate-600">
									{hasDeclinedSigner
										? "Dihentikan"
										: minPendingStep !== null && s.step_order > minPendingStep
											? `Menunggu tahap #${minPendingStep}`
											: `Menunggu ${s.signer_name}`}
								</span>
							{/if}
						</div>
					</li>
				{/each}
			</ul>
		</div>
	{/if}

	<PrintSheet
		{layout}
		letterhead={design.show_letterhead !== false}
		paged
		headerText={fillMergeText(letter?.header_text ?? "", pageFields)}
		footerText={fillMergeText(letter?.footer_text ?? "", pageFields)}
		showPageNumbers={design.show_page_numbers}
		label="Pratinjau cetak surat"
		maxScale={0.92}
	>
		<LetterDocument
			letter={letterView}
			place={layout.place}
			{institution}
			signerName={legacySignerName}
			signerRole={legacySignerRole}
			{signers}
			signerLayout={design.signer_layout}
			signerGapMm={design.signer_gap_mm}
			{qrConfig}
			{verifyUrl}
		/>
	</PrintSheet>
</section>
