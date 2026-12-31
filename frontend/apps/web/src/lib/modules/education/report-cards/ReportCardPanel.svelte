<script lang="ts">
// Printable report card under a report card's details. Scores come from
// `GET /api/v1/academic/report-cards/{id}/print`; letterhead, paper, and font from the
// workspace print profile (the "Rapor" override when set).
import { session } from "#lib";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import {
	defaultProfile,
	type PrintProfile,
	resolveLayout,
} from "../../../print/profile";
import type { Row } from "../../../shared/core/index";
import { Banner, Button } from "../../../shared/ui/index";
import ReportCardPaper from "./ReportCardPaper.svelte";
import type { ReportCardData } from "./reportCard";

const { row }: { code: string; viewKey: string; row: Row } = $props();

let profile = $state<PrintProfile>(defaultProfile());
let data = $state<ReportCardData | null>(null);
let error = $state<string | null>(null);
let loading = $state(true);
let principal = $state("");
let loadSeq = 0;
const layout = $derived(resolveLayout(profile, "report_cards"));

$effect(() => {
	const reportId = String(row.id ?? "");
	const ctxId = session.activeContext?.id ?? "";
	if (!reportId) return;
	const seq = ++loadSeq;
	loading = true;
	error = null;
	try {
		principal = localStorage.getItem(`edutren-report-principal:${ctxId}`) ?? "";
	} catch {
		principal = "";
	}
	void (async () => {
		try {
			const [loaded, res] = await Promise.all([
				loadPrintProfile(),
				session.client.api<ReportCardData>(
					`/academic/report-cards/${encodeURIComponent(reportId)}/print`,
				),
			]);
			if (seq !== loadSeq) return;
			profile = loaded;
			data = res;
			// The name given when the card was published is what guardians print too.
			const published = res.payload.principal_name;
			if (typeof published === "string" && published) principal = published;
		} catch (e) {
			if (seq !== loadSeq) return;
			data = null;
			error = e instanceof Error ? e.message : "Gagal memuat data rapor.";
		} finally {
			if (seq === loadSeq) loading = false;
		}
	})();
});

function rememberPrincipal() {
	try {
		localStorage.setItem(
			`edutren-report-principal:${session.activeContext?.id ?? ""}`,
			principal,
		);
	} catch {
		// Ignore storage quota/privacy mode failures.
	}
}
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-end justify-between gap-3">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Cetak rapor</h2>
			<p class="text-sm text-slate-600">Nilai per mata pelajaran dihitung dari komponen nilai berbobot pada periode rapor ini.</p>
		</div>
		<div class="flex flex-wrap items-end gap-2">
			<label class="block text-sm">
				<span class="mb-1 block text-xs font-medium text-slate-700">Nama kepala lembaga</span>
				<input class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm text-slate-900" maxlength="120" bind:value={principal} onchange={rememberPrincipal} />
			</label>
			<Button variant="primary" icon="printer" onclick={() => window.print()} disabled={!data}>Cetak rapor</Button>
		</div>
	</div>
	{#if loading}
		<p class="text-sm text-slate-600">Memuat data rapor…</p>
	{:else if error}
		<Banner tone="danger">{error}</Banner>
	{:else if data}
		{#if data.status !== "PUBLISHED"}
			<Banner tone="warning">Rapor ini masih draf. Cetakan akan bertanda DRAF sampai rapor dipublikasikan.</Banner>
		{/if}
		{#if data.subjects.length === 0}
			<Banner tone="info">Belum ada nilai untuk siswa ini pada periode rapor. Isi nilai di menu Penilaian agar muncul di rapor.</Banner>
		{/if}
		<PrintSheet {layout} paged label="Pratinjau cetak rapor" maxScale={0.9}>
			<ReportCardPaper {data} {layout} {principal} />
		</PrintSheet>
	{/if}
</section>
