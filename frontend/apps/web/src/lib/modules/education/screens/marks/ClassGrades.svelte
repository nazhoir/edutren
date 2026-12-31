<script lang="ts">
// Grades of one lecture class: the lecturer types a score, the letter follows. Locking the class
// makes the grades final and updates the semester results.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
} from "../../../../shared/ui/index";
import {
	type ClassGrades,
	changesOf,
	letterOf,
	scoreOf,
	type Typed,
	typedOf,
} from "./classGrades";

const { row, onClose, onDone }: ActionPanelProps = $props();

const uid = $props.id();
const path = $derived(
	`/higher_ed/class-offerings/${encodeURIComponent(String(row.id))}/grades`,
);

let sheet = $state<ClassGrades | null>(null);
let typed = $state<Typed>({});
let error = $state<string | null>(null);
let saving = $state<"" | "save" | "lock">("");

const students = $derived(sheet?.students ?? []);
const changes = $derived(sheet ? changesOf(sheet, typed) : []);
const wrong = $derived(
	students.filter((s) => scoreOf(typed[s.krs_item_id]) === undefined).length,
);
const scored = $derived(
	students.filter((s) => typeof scoreOf(typed[s.krs_item_id]) === "number")
		.length,
);
const locked = $derived(
	students.length > 0 && students.every((s) => s.status === "FINAL"),
);
const legend = $derived(
	(sheet?.scale ?? []).map((s) => `${s.letter} mulai ${s.min}`).join(" · "),
);

async function load() {
	error = null;
	try {
		const { data } = await session.client.apiList<{ data: ClassGrades }>(path);
		sheet = data;
		typed = typedOf(data);
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar nilai gagal dimuat.";
	}
}
onMount(() => void load());

async function close() {
	if (saving) return;
	if (
		(changes.length || wrong) &&
		!(await confirmDialog({
			title: "Buang perubahan?",
			message: "Nilai yang baru diketik belum disimpan.",
			confirmLabel: "Buang perubahan",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	onClose();
}

async function save(finalize: boolean) {
	if (!sheet || wrong) return;
	if (
		finalize &&
		!(await confirmDialog({
			title: "Kunci nilai kelas ini?",
			message:
				"Nilai menjadi final dan masuk ke IPS dan IPK. Sesudahnya nilai hanya bisa diubah lewat Revisi nilai dengan alasan.",
			confirmLabel: "Kunci nilai",
			cancelLabel: "Belum",
		}))
	)
		return;
	saving = finalize ? "lock" : "save";
	error = null;
	try {
		await session.client.apiWrite(path, {
			method: "POST",
			body: JSON.stringify({ scores: changes, finalize }),
		});
		onDone(
			finalize
				? `${sheet.title}: nilai ${students.length} mahasiswa dikunci.`
				: `${sheet.title}: ${changes.length} nilai disimpan.`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Nilai gagal disimpan.";
	} finally {
		saving = "";
	}
}
</script>

<Dialog open size="lg" title="Isi nilai" description={sheet?.title} onClose={() => void close()}>
	{#if !sheet}
		{#if error}
			<ErrorState message={error} onRetry={() => void load()} />
		{:else}
			<LoadingState label="Memuat daftar mahasiswa…" />
		{/if}
	{:else if students.length === 0}
		<EmptyState compact icon="users" title="Belum ada mahasiswa" description="Mahasiswa muncul di sini setelah KRS yang memuat kelas ini disetujui." />
	{:else}
		{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if locked}
			<div class="mb-4"><Banner tone="info">Nilai kelas ini sudah final. Untuk mengubahnya, tekan Revisi nilai di menu Nilai mata kuliah.</Banner></div>
		{/if}
		<p class="text-sm font-semibold text-slate-900 tabular-nums" aria-live="polite">{scored} dari {students.length} mahasiswa punya nilai</p>
		<p class="mt-1 text-xs text-slate-600">Isi angka 0–100. Huruf: {legend}.</p>
		<ul class="mt-3 divide-y divide-slate-100 border-t border-slate-200">
			{#each students as student (student.krs_item_id)}
				{@const id = `${uid}-${student.krs_item_id}`}
				{@const text = typed[student.krs_item_id] ?? ""}
				{@const bad = scoreOf(text) === undefined}
				<li class="py-2.5">
					<div class="flex items-center gap-3">
						<label for={id} class="min-w-0 flex-1">
							<span class="block text-sm font-medium break-words text-slate-900">{student.full_name}</span>
							{#if student.nis}<span class="block text-xs text-slate-600 tabular-nums">{student.nis}</span>{/if}
						</label>
						<div class="w-24">
							<input
								{id}
								type="text"
								inputmode="decimal"
								autocomplete="off"
								class="{controlClass} text-right tabular-nums"
								disabled={student.status === "FINAL" || !!saving}
								aria-invalid={bad}
								aria-describedby={bad ? `${id}-error` : `${id}-letter`}
								value={text}
								oninput={(event) => {
									typed = { ...typed, [student.krs_item_id]: event.currentTarget.value };
									error = null;
								}}
							/>
						</div>
						<span id={`${id}-letter`} class="w-6 text-center text-sm font-semibold text-slate-900">{letterOf(sheet.scale, text) || "–"}</span>
					</div>
					{#if bad}<p id={`${id}-error`} class="mt-1 text-right text-xs font-medium text-rose-700">Isi angka 0 sampai 100, paling banyak dua angka di belakang koma.</p>{/if}
				</li>
			{/each}
		</ul>
	{/if}
	{#snippet footer()}
		{#if changes.length}<p class="mr-auto w-full self-center text-sm text-slate-700 sm:w-auto" aria-live="polite">{changes.length} nilai belum disimpan</p>{/if}
		<Button onclick={() => void close()} disabled={!!saving}>{changes.length || wrong ? "Batal" : "Tutup"}</Button>
		{#if students.length > 0 && !locked}
			<Button icon="lock" loading={saving === "lock"} disabled={!!saving || wrong > 0 || scored < students.length} reason={scored < students.length ? "Lengkapi nilai semua mahasiswa dulu" : null} onclick={() => void save(true)}>Kunci nilai</Button>
			<Button variant="primary" icon="save" loading={saving === "save"} disabled={!!saving || wrong > 0 || !changes.length} onclick={() => void save(false)}>Simpan nilai</Button>
		{/if}
	{/snippet}
</Dialog>
