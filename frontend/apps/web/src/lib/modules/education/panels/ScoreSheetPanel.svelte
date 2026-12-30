<script lang="ts">
// Scores of one assessment, a row per pupil of the class. Only its teacher may fill it in.
import { session } from "#lib";
import type { Row } from "../../../shared/core/index";
import { controlClass } from "../../../shared/ui/form/control";
import { Banner, Button } from "../../../shared/ui/index";

const {
	row,
	onChange,
}: { code: string; viewKey: string; row: Row; onChange?: () => void } = $props();

interface Pupil {
	student_id: string;
	full_name: string;
	nis: string | null;
	member?: boolean;
	assignment_id?: string | null;
}
interface Score {
	student_id: string;
	score: number | string;
}
type Entry = Pupil & { saved: number | null; value: number | null; error: string };

let entries = $state<Entry[]>([]);
let teaches = $state(false);
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let seq = 0;

const changed = $derived(
	entries.filter(({ value, saved }) => value !== null && value !== saved),
);

async function load(assessment: Row) {
	const turn = ++seq;
	loading = true;
	error = null;
	const scoresOf = `/api/v1/academic/grade-components/${encodeURIComponent(String(assessment.id))}/scores`;
	try {
		const [mine, scores] = await Promise.all([
			session.client.api<Row[]>("/api/v1/academic/teaching-assignments/mine"),
			session.client.api<Score[]>(scoresOf),
		]);
		const own = mine.find(
			(one) =>
				one.study_group_id === assessment.study_group_id &&
				String(one.subject).toLowerCase() ===
					String(assessment.subject).toLowerCase(),
		);
		// A class split into groups gives each teacher only the pupils of their own group.
		const { students, groups = [] } = await session.client.api<{
			students: Pupil[];
			groups?: unknown[];
		}>(
			own
				? `/api/v1/academic/teaching-assignments/${own.id}/roster`
				: `/api/v1/academic/study-groups/${assessment.study_group_id}/members`,
		);
		if (turn !== seq) return;
		const given = new Map(
			scores.map(({ student_id, score }) => [student_id, Number(score)]),
		);
		teaches = Boolean(own);
		entries = students
			.filter(
				(one) =>
					given.has(one.student_id) ||
					(own
						? groups.length <= 1 || one.assignment_id === own.id
						: one.member),
			)
			.map((one) => {
				const saved = given.get(one.student_id) ?? null;
				return { ...one, saved, value: saved, error: "" };
			});
	} catch (e) {
		if (turn === seq)
			error = e instanceof Error ? e.message : "Daftar nilai gagal dimuat.";
	} finally {
		if (turn === seq) loading = false;
	}
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	saving = true;
	notice = null;
	error = null;
	let done = 0;
	const todo = [...changed];
	for (const entry of todo) {
		entry.error = "";
		try {
			await session.client.api(
				`/api/v1/academic/grade-components/${encodeURIComponent(String(row.id))}/scores`,
				{
					method: "POST",
					body: JSON.stringify({
						student_id: entry.student_id,
						score: entry.value,
					}),
				},
			);
			done += 1;
			entry.saved = entry.value;
		} catch (e) {
			entry.error = e instanceof Error ? e.message : "Gagal disimpan.";
		}
	}
	saving = false;
	if (done) notice = `${done} nilai disimpan.`;
	if (done < todo.length)
		error = `${todo.length - done} nilai belum tersimpan. Lihat keterangan di barisnya.`;
	else await load(row);
	onChange?.();
}

$effect(() => {
	void load(row);
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div>
		<h2 class="text-base font-semibold text-slate-900">Nilai siswa</h2>
		<p class="text-sm text-slate-600">
			{teaches
				? "Isi 0 sampai 100. Mengubah nilai yang sudah ada dicatat sebagai remedial."
				: "Nilai diisi oleh guru yang mengajar mapel dan kelas ini."}
		</p>
	</div>
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger">{error}</Banner>{/if}
	{#if loading}
		<p class="py-6 text-center text-sm text-slate-600" role="status">Memuat daftar siswa…</p>
	{:else if entries.length === 0}
		<p class="py-6 text-center text-sm text-slate-600">Belum ada siswa di kelas ini.</p>
	{:else}
		<form class="space-y-3" onsubmit={save}>
			<ul class="divide-y divide-slate-100">
				{#each entries as entry (entry.student_id)}
					<li class="flex flex-wrap items-center gap-3 py-2">
						<label class="min-w-0 flex-1 text-sm" for="score-{entry.student_id}">
							<span class="font-medium text-slate-900">{entry.full_name}</span>
							{#if entry.nis}<span class="text-slate-500"> · {entry.nis}</span>{/if}
							{#if entry.error}<span class="block text-rose-700">{entry.error}</span>{/if}
						</label>
						{#if teaches}
							<div class="w-24">
								<input id="score-{entry.student_id}" class="{controlClass} text-right tabular-nums" type="number" min="0" max="100" step="0.01" bind:value={entry.value} />
							</div>
						{:else}
							<span id="score-{entry.student_id}" class="w-24 text-right text-sm tabular-nums">{entry.saved ?? "–"}</span>
						{/if}
					</li>
				{/each}
			</ul>
			{#if teaches}
				<Button type="submit" variant="primary" loading={saving} disabled={!changed.length}>
					Simpan nilai{changed.length ? ` (${changed.length})` : ""}
				</Button>
			{/if}
		</form>
	{/if}
</section>
