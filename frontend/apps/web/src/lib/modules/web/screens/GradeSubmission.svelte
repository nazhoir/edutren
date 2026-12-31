<script lang="ts">
// Grades the work of a student with the answer on the same page.
import { session } from "#lib";
import type { ActionPanelProps } from "../../../app/actions";
import { relationLabel } from "../../../app/data/relationLabels.svelte";
import { downloadFile, isFileRef } from "../../../app/data/privateFile";
import { dateTimeShortId } from "../../../shared/core/format";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, Dialog } from "../../../shared/ui/index";

const { row, onClose, onDone }: ActionPanelProps = $props();

// svelte-ignore state_referenced_locally
let score = $state(row.score == null ? "" : String(row.score));
// svelte-ignore state_referenced_locally
let feedback = $state(String(row.feedback ?? ""));
let busy = $state(false);
let error = $state<string | null>(null);

const student = $derived(relationLabel("mod_students", String(row.student_id)) ?? "siswa");

async function openFile() {
	error = null;
	try {
		await downloadFile(String(row.file_key));
	} catch (e) {
		error = e instanceof Error ? e.message : "Berkas gagal dibuka.";
	}
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	const value = Number(score.replace(",", "."));
	if (busy) return;
	if (!score.trim() || !Number.isFinite(value) || value < 0) {
		error = "Isi nilai dengan angka, paling kecil 0.";
		return;
	}
	busy = true;
	error = null;
	try {
		await session.client.apiWrite(
			`/elearning/submissions/${encodeURIComponent(String(row.id))}/grade`,
			{
				method: "PATCH",
				body: JSON.stringify({ score: value, feedback: feedback.trim() || null }),
			},
		);
		onDone("Nilai tersimpan dan terlihat oleh siswa.");
	} catch (e) {
		error = e instanceof Error ? e.message : "Nilai gagal disimpan.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog open size="lg" title="Nilai tugas {student}" {onClose}>
	<form id="grade-form" class="space-y-4" onsubmit={save} novalidate>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<section class="rounded-md border border-slate-200 bg-slate-50 px-4 py-3 text-sm text-slate-800" aria-label="Jawaban siswa">
			<p class="text-xs text-slate-600">Dikumpulkan {dateTimeShortId(row.submitted_at as string)}{row.status === "LATE" ? ", terlambat" : ""}</p>
			{#if row.answer_text}<p class="mt-2 max-h-72 overflow-y-auto whitespace-pre-line">{row.answer_text}</p>{/if}
			{#if isFileRef(row.file_key)}<div class="mt-2"><Button size="sm" icon="download" onclick={() => void openFile()}>Buka berkas</Button></div>{/if}
			{#if !row.answer_text && !row.file_key}<p class="mt-2">Tidak ada jawaban tertulis atau berkas.</p>{/if}
		</section>
		<label class="{fieldLabelClass} max-w-40">
			<span class={fieldLabelTextClass}>Nilai</span>
			<input class={controlClass} inputmode="decimal" bind:value={score} data-autofocus />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Catatan untuk siswa</span>
			<textarea class={controlClass} rows="3" bind:value={feedback}></textarea>
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={onClose}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => (document.getElementById("grade-form") as HTMLFormElement | null)?.requestSubmit()}>Simpan nilai</Button>
	{/snippet}
</Dialog>
