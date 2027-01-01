<script lang="ts">
// Who worked on a quiz, and who reached its pass mark.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../app/actions";
import { dateTimeShortId, num } from "../../../shared/core/format";
import { Button, Dialog, stackTable } from "../../../shared/ui/index";

const { row, onClose }: ActionPanelProps = $props();

interface Result {
	student_id: string;
	student_name: string;
	submitted_at: string | null;
	score: number | null;
	status: "NOT_STARTED" | "IN_PROGRESS" | "SUBMITTED" | "GRADED";
	passed: boolean | null;
}
const STATE = {
	NOT_STARTED: "Belum mengerjakan",
	IN_PROGRESS: "Sedang mengerjakan",
	SUBMITTED: "Menunggu nilai",
	GRADED: "Dinilai",
};

let results = $state<{ kktp: number; rows: Result[] } | null>(null);
let error = $state<string | null>(null);

async function load() {
	error = null;
	try {
		results = await session.client.api(
			`/elearning/quizzes/${encodeURIComponent(String(row.id))}/results`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Hasil kuis gagal dimuat.";
	}
}
onMount(() => void load());

const graded = $derived(
	results?.rows.filter(({ status }) => status === "GRADED") ?? [],
);
const passed = $derived(graded.filter((one) => one.passed).length);
</script>

<Dialog open size="lg" title="Hasil {row.title}" {onClose}>
	{#if error}
		<ErrorState message={error} onRetry={() => void load()} />
	{:else if !results}
		<LoadingState label="Memuat hasil…" />
	{:else if results.rows.length === 0}
		<p class="text-sm text-slate-700">Kelas ini belum punya peserta.</p>
	{:else}
		<p class="mb-3 text-sm text-slate-700">{graded.length} dari {results.rows.length} siswa sudah dinilai, {passed} tuntas dengan batas nilai {results.kktp}.</p>
		<div class="overflow-x-auto rounded-lg border border-slate-200">
			<table {@attach stackTable} class="min-w-full divide-y divide-slate-200 text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600">
					<tr><th class="px-3 py-2">Siswa</th><th class="px-3 py-2">Dikumpulkan</th><th class="px-3 py-2 text-right">Nilai</th><th class="px-3 py-2">Keterangan</th></tr>
				</thead>
				<tbody class="divide-y divide-slate-100 text-slate-800">
					{#each results.rows as one (one.student_id)}
						<tr>
							<td class="px-3 py-2">{one.student_name}</td>
							<td class="px-3 py-2">{one.submitted_at ? dateTimeShortId(one.submitted_at) : ""}</td>
							<td class="px-3 py-2 text-right tabular-nums">{one.score === null ? "" : num(one.score)}</td>
							<td class="px-3 py-2">{one.status === "GRADED" ? (one.passed ? "Tuntas" : "Belum tuntas") : STATE[one.status]}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		<p class="mt-3 text-xs text-slate-600">Soal uraian dinilai di Ujian CBT, bagian Hasil ujian.</p>
	{/if}
	{#snippet footer()}<Button onclick={onClose}>Tutup</Button>{/snippet}
</Dialog>
