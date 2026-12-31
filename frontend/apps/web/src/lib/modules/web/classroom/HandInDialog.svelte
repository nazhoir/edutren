<script lang="ts">
// Hands in the answer of a task: text, one file, or both. It can be changed until it is graded.
import { session } from "#lib";
import { mimeOf, readDataUrl } from "../../../app/data/privateFile";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, Dialog } from "../../../shared/ui/index";
import type { Task } from "./classroom";

const {
	task,
	onClose,
	onDone,
}: { task: Task; onClose: () => void; onDone: (message: string) => void } = $props();

// svelte-ignore state_referenced_locally
let answer = $state(task.answer_text ?? "");
// svelte-ignore state_referenced_locally
let kept = $state(task.file_key);
let file = $state<File | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);

const path = $derived(`/portal/elearning/assignments/${encodeURIComponent(task.id)}`);

async function submit(event: SubmitEvent) {
	event.preventDefault();
	if (busy) return;
	if (!answer.trim() && !file && !kept) {
		error = "Tulis jawaban atau pilih berkas dulu.";
		return;
	}
	busy = true;
	error = null;
	try {
		if (file) {
			const { data: stored } = await session.client.apiWrite<{ id: string }>(`${path}/files`, {
				method: "POST",
				body: JSON.stringify({
					file_name: file.name,
					mime_type: mimeOf(file),
					content_base64: await readDataUrl(file),
				}),
			});
			// Kept in case the next step fails, so the file is not sent twice.
			kept = `file:${stored.id}`;
			file = null;
		}
		const { data: row } = await session.client.apiWrite<{ status: string }>(`${path}/submission`, {
			method: "POST",
			body: JSON.stringify({ answer_text: answer.trim() || null, file_key: kept }),
		});
		onDone(
			row.status === "LATE"
				? "Tugas terkumpul dan dicatat terlambat."
				: "Tugas terkumpul. Nilainya tampil di sini setelah guru memeriksa.",
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Tugas gagal dikirim.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog open title="Kumpulkan {task.title}" onClose={() => { if (!busy) onClose(); }}>
	<form id="hand-in-form" class="space-y-4" onsubmit={submit} novalidate>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jawaban</span>
			<textarea class={controlClass} rows="8" maxlength="20000" bind:value={answer} data-autofocus></textarea>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>{kept ? "Ganti berkas" : "Berkas (boleh kosong)"}</span>
			<input type="file" class={controlClass} accept="application/pdf,image/jpeg,image/png,image/webp" onchange={(event) => (file = event.currentTarget.files?.[0] ?? null)} />
			<span class="mt-1 block text-xs text-slate-600">PDF atau foto. {kept ? "Berkas yang lama tetap dipakai bila tidak diganti." : ""}</span>
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={onClose}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => (document.getElementById("hand-in-form") as HTMLFormElement | null)?.requestSubmit()}>Kumpulkan</Button>
	{/snippet}
</Dialog>
