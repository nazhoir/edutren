<script lang="ts">
// The report card as it is printed, for staff and for the portal.
import { longDate, type ResolvedLayout } from "../../../print/profile";
import type { ReportCardData } from "./reportCard";

const {
	data,
	layout,
	principal = "",
}: {
	data: ReportCardData;
	layout: ResolvedLayout;
	principal?: string;
} = $props();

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

const average = $derived.by(() => {
	const scores = data.subjects
		.map((s) => s.score)
		.filter((s): s is number => s !== null);
	return scores.length
		? scores.reduce((a, b) => a + b, 0) / scores.length
		: null;
});
const notes = $derived(
	typeof data.payload.homeroom_note === "string"
		? (data.payload.homeroom_note as string)
		: typeof data.payload.note === "string"
			? (data.payload.note as string)
			: "",
);
const attendance = $derived(
	(data.payload.attendance ?? null) as {
		sick?: number;
		permit?: number;
		absent?: number;
	} | null,
);

/** Mastery against the subject's KKTP (minimum criterion set per grade component). */
function mastery(score: number | null, kktp: number | null): string {
	if (score === null) return "-";
	return score >= (kktp ?? 75) ? "Tuntas" : "Belum tuntas";
}

const fmt = (n: number | null) =>
	n === null ? "-" : n.toLocaleString("id-ID", { maximumFractionDigits: 1 });
</script>

<div class="rapor">
	{#if data.status !== "PUBLISHED"}<div class="draft">DRAF</div>{/if}
	<h3 class="title">LAPORAN HASIL BELAJAR</h3>
	<table class="ident">
		<tbody>
			<tr><td>Nama</td><td>:</td><td><strong>{data.student.full_name}</strong></td><td>Kelas</td><td>:</td><td>{data.study_group ?? "-"}</td></tr>
			<tr><td>NIS / NISN</td><td>:</td><td>{data.student.nis ?? "-"} / {data.student.nisn ?? "-"}</td><td>Tahun ajaran</td><td>:</td><td>{data.period_name}</td></tr>
		</tbody>
	</table>
	<table class="lined">
		<thead>
			<tr><th style="width:2.6em">No</th><th style="width:28%">Mata pelajaran</th><th style="width:4.5em">Nilai</th><th style="width:6.5em">Ketuntasan</th><th>Capaian kompetensi</th></tr>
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
		<table class="lined">
			<thead><tr><th>Tema</th><th>Dimensi</th><th>Capaian</th><th>Catatan</th></tr></thead>
			<tbody>
				{#each data.cocurricular as item, i (i)}
					<tr><td>{item.theme}</td><td>{DIMENSIONS[item.dimension] ?? item.dimension}</td><td>{LEVELS[item.level] ?? item.level}</td><td>{item.note ?? ""}</td></tr>
				{/each}
			</tbody>
		</table>
	{/if}
	<p class="section">Ekstrakurikuler</p>
	<table class="lined">
		<thead><tr><th style="width:2.6em">No</th><th>Kegiatan</th><th style="width:7em">Predikat</th><th>Keterangan</th></tr></thead>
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
		<table class="lined narrow">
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

<style>
	/* Class names here must not be Tailwind utilities: `grid` once took the tables apart. */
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
	.lined {
		margin-bottom: 0.8em;
	}
	.lined th,
	.lined td {
		border: 0.2mm solid #000;
		padding: 0.15em 0.4em;
		vertical-align: top;
	}
	.lined th {
		font-weight: 700;
		text-align: center;
	}
	.lined tr {
		break-inside: avoid;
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
		break-after: avoid;
	}
	.note {
		break-inside: avoid;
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
