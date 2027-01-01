<script lang="ts">
// The answers of one student: what the server marked, and points for what a teacher has to read.
import { EdutrenApiError } from "@edutren/api-client";
import { session } from "#lib";
import { num } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { controlClass } from "../../../shared/ui/form/control";
import { Banner, Button, StatusBadge } from "../../../shared/ui/index";
import { answerLines } from "../exams/exam";
import { changedPoints, needsPoints, type SheetItem } from "../exams/grading";

interface Sheet {
	status: string;
	score: number | null;
	items: SheetItem[];
}

const {
	row,
	onChange,
}: { code: string; viewKey: string; row: Row; onChange?: () => void } =
	$props();

const attemptId = $derived(String(row.id ?? ""));
// The sheet shows the answer key, so only people who write questions may open it.
const mayGrade = $derived(
	session.isSuperadmin || session.permissions.includes("TEACHING_WRITE"),
);

let sheet = $state<Sheet | null>(null);
let typed = $state<Record<string, string>>({});
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let saving = $state(false);

const running = $derived(sheet?.status === "IN_PROGRESS");
const waiting = $derived(sheet?.items.filter(needsPoints).length ?? 0);
const changes = $derived(changedPoints(sheet?.items ?? [], typed));

function take(next: Sheet) {
	sheet = next;
	typed = Object.fromEntries(
		next.items.map((item) => [
			item.question_id,
			item.manual_score === null ? "" : String(item.manual_score),
		]),
	);
}

async function load(id: string) {
	error = null;
	try {
		const body = await session.client.apiList<{ data: Sheet }>(
			`/cbt/attempts/${encodeURIComponent(id)}/answers`,
		);
		if (id === attemptId) take(body.data);
	} catch (e) {
		if (id === attemptId)
			error = e instanceof Error ? e.message : "Jawaban gagal dimuat.";
	}
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	if ("error" in changes) {
		error = changes.error;
		return;
	}
	saving = true;
	error = null;
	notice = null;
	try {
		const body = await session.client.apiWrite<Sheet>(
			`/cbt/attempts/${encodeURIComponent(attemptId)}/grade`,
			{
				method: "POST",
				body: JSON.stringify({ scores: changes.scores }),
			},
		);
		take(body.data);
		onChange?.();
		notice =
			body.data.score === null
				? "Poin disimpan. Nilai akhir keluar setelah semua jawaban diberi poin."
				: `Poin disimpan. Nilai akhir ${num(body.data.score)} sudah terlihat oleh siswa.`;
	} catch (e) {
		error =
			e instanceof EdutrenApiError || e instanceof Error
				? e.message
				: "Poin belum tersimpan.";
	} finally {
		saving = false;
	}
}

$effect(() => {
	sheet = null;
	notice = null;
	if (attemptId && mayGrade) void load(attemptId);
});
</script>

{#if mayGrade}
	<section class="space-y-4 rounded-xl border border-slate-200 bg-white p-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div>
				<h2 class="text-base font-semibold text-slate-900">Periksa jawaban</h2>
				{#if sheet && !running}
					<p class="text-sm text-slate-600">{waiting > 0 ? `${waiting} jawaban menunggu poin dari Anda.` : "Semua jawaban sudah dinilai."}</p>
				{/if}
			</div>
			{#if sheet?.score !== null && sheet?.score !== undefined}
				<p class="text-sm text-slate-700">Nilai akhir <span class="ml-1 text-xl font-semibold text-slate-900 tabular-nums">{num(sheet.score)}</span></p>
			{/if}
		</div>
		{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
		{#if error}
			<Banner tone="danger">
				{error}
				{#snippet actions()}{#if !sheet}<Button size="sm" onclick={() => void load(attemptId)}>Coba lagi</Button>{/if}{/snippet}
			</Banner>
		{/if}
		{#if !sheet}
			{#if !error}<p class="text-sm text-slate-600" role="status">Memuat jawaban…</p>{/if}
		{:else if running}
			<p class="text-sm text-slate-700">Siswa masih mengerjakan ujian ini. Jawaban dapat dinilai setelah dikumpulkan.</p>
		{:else if sheet.items.length === 0}
			<p class="text-sm text-slate-700">Bank soal ujian ini kosong.</p>
		{:else}
			<form onsubmit={save} novalidate class="space-y-4">
				<ol class="divide-y divide-slate-200">
					{#each sheet.items as item, index (item.question_id)}
						{@const lines = answerLines(item.question_type, item.options, item.answer)}
						{@const key = answerLines(item.question_type, item.options, (item.answer_key as { correct?: unknown } | null)?.correct)}
						<li class="grid gap-3 py-4 md:grid-cols-[minmax(0,1fr)_12rem]">
							<div class="min-w-0 space-y-2 text-sm">
								<p class="font-medium whitespace-pre-line text-slate-900">{index + 1}. {item.prompt}</p>
								{#if lines.length === 0}
									<p class="text-slate-600">Tidak dijawab</p>
								{:else}
									<div class="text-slate-900"><p class="text-xs font-medium text-slate-600">Jawaban siswa</p>{#each lines as line, i (i)}<p class="break-words whitespace-pre-line">{line}</p>{/each}</div>
								{/if}
								{#if item.is_correct === false && key.length > 0}
									<div class="text-slate-800"><p class="text-xs font-medium text-slate-600">Kunci jawaban</p>{#each key as line, i (i)}<p class="break-words">{line}</p>{/each}</div>
								{/if}
							</div>
							<div class="space-y-2">
								{#if needsPoints(item)}
									<StatusBadge value="WAITING" tone="warning" label="Perlu dinilai" />
								{:else if item.manual_score !== null}
									<StatusBadge value="GRADED" tone="info" label="Dinilai guru" />
								{:else}
									<StatusBadge value={item.is_correct ? "RIGHT" : "WRONG"} tone={item.is_correct ? "success" : "danger"} label={item.is_correct ? "Benar" : "Salah"} />
								{/if}
								{#if lines.length > 0 && (item.question_type === "ESSAY" || item.question_type === "SHORT_ANSWER" || item.is_correct === null)}
									<label class="block text-sm">
										<span class="mb-1 block font-medium text-slate-800">Poin (0 sampai 100)</span>
										<input class={controlClass} type="number" inputmode="decimal" min="0" max="100" step="any" aria-label="Poin soal {index + 1}, 0 sampai 100" placeholder={item.is_correct === null ? "" : item.is_correct ? "100" : "0"} value={typed[item.question_id] ?? ""} oninput={(e) => (typed = { ...typed, [item.question_id]: e.currentTarget.value })} />
									</label>
								{/if}
							</div>
						</li>
					{/each}
				</ol>
				<div class="flex justify-end">
					<Button type="submit" variant="primary" loading={saving} reason={"scores" in changes && changes.scores.length === 0 ? "Belum ada poin yang diubah" : null}>Simpan poin</Button>
				</div>
			</form>
		{/if}
	</section>
{/if}
