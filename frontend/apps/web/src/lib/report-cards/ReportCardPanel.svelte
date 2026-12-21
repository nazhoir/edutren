<script lang="ts">
// Printable report card under a report card's details. Scores come from
// `GET /api/v1/academic/report-cards/{id}/print`; letterhead, paper, and font from the
// workspace print profile (the "Rapor" override when set).
import { session } from "#lib";
import { loadPrintProfile } from "../print/loadProfile";
import PrintSheet from "../print/PrintSheet.svelte";
import { defaultProfile, longDate, type PrintProfile, resolveLayout } from "../print/profile";
import type { Row } from "../shared/core/index";
import { Banner, Button } from "../shared/ui/index";

const { row }: { code: string; viewKey: string; row: Row } = $props();

interface SubjectLine {
	subject: string;
	score: number | null;
	kktp: number | null;
	narrative: string | null;
}
interface PrintData {
	status: string;
	published_at: string | null;
	payload: Record<string, unknown>;
	period_name: string;
	template: { name: string; format: string };
	student: { full_name: string; nis: string | null; nisn: string | null };
	study_group: string | null;
	homeroom_teacher: string | null;
	subjects: SubjectLine[];
	extracurriculars: { name: string; predicate: string; note: string | null }[];
	cocurricular: { theme: string; dimension: string; level: string; note: string | null }[];
}

const PREDICATES: Record<string, string> = {
	SANGAT_BAIK: "Sangat baik",
	BAIK: "Baik",
	CUKUP: "Cukup",
	KURANG: "Kurang",
};
const LEVELS: Record<string, string> = {
	BB: "Belum berkembang",
	MB: "Mulai berkembang",
	BSH: "Berkembang sesuai harapan",
	SB: "Sangat berkembang",
};
const DIMENSIONS: Record<string, string> = {
	KEIMANAN: "Keimanan dan ketakwaan",
	KEWARGAAN: "Kewargaan",
	PENALARAN_KRITIS: "Penalaran kritis",
	KREATIVITAS: "Kreativitas",
	KOLABORASI: "Kolaborasi",
	KEMANDIRIAN: "Kemandirian",
	KESEHATAN: "Kesehatan",
	KOMUNIKASI: "Komunikasi",
};

let profile = $state<PrintProfile>(defaultProfile());
let data = $state<PrintData | null>(null);
let error = $state<string | null>(null);
let loading = $state(true);
let principal = $state("");
let loadSeq = 0;
const layout = $derived(resolveLayout(profile, "report_cards"));
const average = $derived.by(() => {
	const scores = (data?.subjects ?? []).map((s) => s.score).filter((s): s is number => s !== null);
	return scores.length ? scores.reduce((a, b) => a + b, 0) / scores.length : null;
});
const notes = $derived(
	typeof data?.payload?.homeroom_note === "string"
		? (data.payload.homeroom_note as string)
		: typeof data?.payload?.note === "string"
			? (data.payload.note as string)
			: "",
);
const attendance = $derived(
	(data?.payload?.attendance ?? null) as { sick?: number; permit?: number; absent?: number } | null,
);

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
				session.client.api<PrintData>(`/academic/report-cards/${encodeURIComponent(reportId)}/print`),
			]);
			if (seq !== loadSeq) return;
			profile = loaded;
			data = res;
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
		localStorage.setItem(`edutren-report-principal:${session.activeContext?.id ?? ""}`, principal);
	} catch {
		// Ignore storage quota/privacy mode failures.
	}
}

/** Mastery against the subject's KKTP (minimum criterion set per grade component). */
function mastery(score: number | null, kktp: number | null): string {
	if (score === null) return "-";
	return score >= (kktp ?? 75) ? "Tuntas" : "Belum tuntas";
}

const fmt = (n: number | null) => (n === null ? "-" : n.toLocaleString("id-ID", { maximumFractionDigits: 1 }));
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
		<PrintSheet {layout} label="Pratinjau cetak rapor" maxScale={0.9}>
			<div class="rapor">
				{#if data.status !== "PUBLISHED"}<div class="draft">DRAF</div>{/if}
				<h3 class="title">LAPORAN HASIL BELAJAR</h3>
				<table class="ident">
					<tbody>
						<tr><td>Nama</td><td>:</td><td><strong>{data.student.full_name}</strong></td><td>Kelas</td><td>:</td><td>{data.study_group ?? "-"}</td></tr>
						<tr><td>NIS / NISN</td><td>:</td><td>{data.student.nis ?? "-"} / {data.student.nisn ?? "-"}</td><td>Tahun ajaran</td><td>:</td><td>{data.period_name}</td></tr>
					</tbody>
				</table>
				<table class="grid">
					<thead>
						<tr><th style="width:2em">No</th><th>Mata pelajaran</th><th style="width:4.5em">Nilai</th><th style="width:6.5em">Ketuntasan</th><th>Capaian kompetensi</th></tr>
					</thead>
					<tbody>
						{#each data.subjects as subject, i (subject.subject)}
							<tr>
								<td class="c">{i + 1}</td>
								<td>{subject.subject}</td>
								<td class="c">{fmt(subject.score)}</td>
								<td class="c">{mastery(subject.score, subject.kktp)}</td>
								<td>{subject.narrative ?? ""}</td>
							</tr>
						{:else}
							<tr><td colspan="5" class="c">Belum ada nilai.</td></tr>
						{/each}
						{#if average !== null}
							<tr><td></td><td><strong>Rata-rata</strong></td><td class="c"><strong>{fmt(average)}</strong></td><td colspan="2"></td></tr>
						{/if}
					</tbody>
				</table>
				{#if data.cocurricular.length}
					<p class="section">Kokurikuler</p>
					<table class="grid">
						<thead><tr><th>Tema</th><th>Dimensi</th><th>Capaian</th><th>Catatan</th></tr></thead>
						<tbody>
							{#each data.cocurricular as item, i (i)}
								<tr><td>{item.theme}</td><td>{DIMENSIONS[item.dimension] ?? item.dimension}</td><td>{LEVELS[item.level] ?? item.level}</td><td>{item.note ?? ""}</td></tr>
							{/each}
						</tbody>
					</table>
				{/if}
				<p class="section">Ekstrakurikuler</p>
				<table class="grid">
					<thead><tr><th style="width:2em">No</th><th>Kegiatan</th><th style="width:7em">Predikat</th><th>Keterangan</th></tr></thead>
					<tbody>
						{#each data.extracurriculars as item, i (i)}
							<tr><td class="c">{i + 1}</td><td>{item.name}</td><td>{PREDICATES[item.predicate] ?? item.predicate}</td><td>{item.note ?? ""}</td></tr>
						{:else}
							<tr><td colspan="4" class="c">-</td></tr>
						{/each}
					</tbody>
				</table>
				{#if attendance}
					<p class="section">Ketidakhadiran</p>
					<table class="grid narrow">
						<tbody>
							<tr><td>Sakit</td><td class="c">{attendance.sick ?? 0} hari</td></tr>
							<tr><td>Izin</td><td class="c">{attendance.permit ?? 0} hari</td></tr>
							<tr><td>Tanpa keterangan</td><td class="c">{attendance.absent ?? 0} hari</td></tr>
						</tbody>
					</table>
				{/if}
				{#if notes}
					<p class="section">Catatan wali kelas</p>
					<div class="note">{notes}</div>
				{/if}
				<table class="signs">
					<tbody>
						<tr>
							<td>Mengetahui,<br />Orang tua/wali</td>
							<td>{layout.place ? `${layout.place}, ` : ""}{longDate(data.published_at ?? new Date())}<br />Wali kelas</td>
						</tr>
						<tr class="space"><td></td><td></td></tr>
						<tr>
							<td>(..............................)</td>
							<td><strong class="u">{data.homeroom_teacher ?? "(..............................)"}</strong></td>
						</tr>
						<tr>
							<td colspan="2" class="c head">Mengetahui,<br />Kepala lembaga<div class="gap"></div><strong class="u">{principal || "(..............................)"}</strong></td>
						</tr>
					</tbody>
				</table>
			</div>
		</PrintSheet>
	{/if}
</section>

<style>
	.rapor {
		position: relative;
	}
	.draft {
		position: absolute;
		right: 0;
		top: 0;
		border: 0.4mm solid #000;
		padding: 0 0.6em;
		font-weight: 700;
		letter-spacing: 0.1em;
	}
	.title {
		text-align: center;
		font-weight: 700;
		margin-bottom: 0.8em !important;
	}
	.ident {
		margin-bottom: 0.8em;
	}
	.ident td {
		padding: 0 0.35em 0 0;
		vertical-align: top;
	}
	.grid {
		margin-bottom: 0.8em;
	}
	.grid th,
	.grid td {
		border: 0.2mm solid #000;
		padding: 0.15em 0.4em;
		vertical-align: top;
	}
	.grid th {
		font-weight: 700;
		text-align: center;
	}
	.narrow {
		width: 60% !important;
	}
	.c {
		text-align: center;
	}
	.section {
		font-weight: 700;
		margin: 0.6em 0 0.3em !important;
	}
	.note {
		border: 0.2mm solid #000;
		padding: 0.4em;
		min-height: 3em;
		margin-bottom: 0.8em;
	}
	.signs {
		margin-top: 1.2em;
		break-inside: avoid;
	}
	.signs td {
		width: 50%;
		text-align: center;
		vertical-align: top;
	}
	.signs .space td {
		height: 4em;
	}
	.signs .head {
		padding-top: 1.2em;
	}
	.gap {
		height: 4em;
	}
	.u {
		text-decoration: underline;
	}
</style>
