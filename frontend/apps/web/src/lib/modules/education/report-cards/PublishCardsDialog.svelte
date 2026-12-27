<script lang="ts">
// Publish the report cards of a class: pick the class, check who is ready, publish.
import { ErrorState, LoadingState } from "@edutren/ui";
import { SvelteSet } from "svelte/reactivity";
import { session } from "#lib";
import EntityPicker from "../../../app/data/EntityPicker.svelte";
import { controlClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	Dialog,
	EmptyState,
	StatusBadge,
} from "../../../shared/ui/index";
import type { ClassCards } from "./reportCard";

const {
	onClose,
	onDone,
}: { onClose: () => void; onDone: (message: string) => void } = $props();

let group = $state<string | null>(null);
let list = $state<ClassCards | null>(null);
let principal = $state("");
let error = $state<string | null>(null);
let saving = $state(false);
const chosen = new SvelteSet<string>();
let seq = 0;

const open = $derived(
	(list?.students ?? []).filter((s) => s.status !== "PUBLISHED"),
);
const without = $derived(open.filter((s) => s.subjects === 0).length);
const all = $derived(
	open.length > 0 && open.every((s) => chosen.has(s.student_id)),
);

async function load(id: string) {
	const mine = ++seq;
	error = null;
	list = null;
	chosen.clear();
	try {
		const { data } = await session.client.apiList<{ data: ClassCards }>(
			"/api/v1/academic/report-cards/class",
			new URLSearchParams({ study_group_id: id }).toString(),
		);
		if (mine !== seq) return;
		list = data;
		principal ||= data.principal_name ?? "";
		// An empty report card is rarely meant to go out, so those wait for a deliberate tick.
		for (const s of data.students)
			if (s.status !== "PUBLISHED" && s.subjects > 0) chosen.add(s.student_id);
	} catch (e) {
		if (mine === seq)
			error = e instanceof Error ? e.message : "Daftar siswa gagal dimuat.";
	}
}

function pick(id: string | null) {
	group = id;
	seq++;
	list = null;
	error = null;
	if (id) void load(id);
}

function toggle(id: string) {
	if (!chosen.delete(id)) chosen.add(id);
}

function toggleAll() {
	const clear = all;
	for (const s of open)
		clear ? chosen.delete(s.student_id) : chosen.add(s.student_id);
}

async function publish() {
	if (!list || !chosen.size) return;
	saving = true;
	error = null;
	try {
		const { data } = await session.client.apiWrite<{ published: number }>(
			"/api/v1/academic/report-cards/publish",
			{
				method: "POST",
				body: JSON.stringify({
					study_group_id: group,
					student_ids: [...chosen],
					principal_name: principal.trim() || null,
				}),
			},
		);
		onDone(
			`${list.class_name}: ${data.published} rapor terbit dan bisa dicetak dari portal siswa dan wali.`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Rapor gagal diterbitkan.";
	} finally {
		saving = false;
	}
}
</script>

<Dialog
	open
	size="lg"
	title="Terbitkan rapor per kelas"
	description="Setelah terbit, siswa dan wali bisa melihat dan mencetak rapor dari portal."
	onClose={() => !saving && onClose()}
>
	<div class="grid gap-4 sm:grid-cols-2">
		<div>
			<label for="publish-group" class="{fieldLabelTextClass} text-sm">Rombel <span class="text-rose-600">*</span></label>
			<EntityPicker id="publish-group" table="edu_study_groups" value={group} disabled={saving} placeholder="Cari rombel…" onChange={pick} />
		</div>
		<div>
			<label for="publish-principal" class="{fieldLabelTextClass} text-sm">Nama kepala lembaga</label>
			<input id="publish-principal" class={controlClass} maxlength="120" placeholder="Tercetak di bawah tanda tangan" disabled={saving} bind:value={principal} />
		</div>
	</div>
	<div class="mt-5 border-t border-slate-200 pt-4">
		{#if error && list}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if !group}
			<p class="py-6 text-center text-sm text-slate-600">Pilih rombel untuk menampilkan daftar siswa.</p>
		{:else if error && !list}
			<ErrorState message={error} onRetry={() => group && void load(group)} />
		{:else if !list}
			<LoadingState label="Memuat daftar siswa…" />
		{:else if list.students.length === 0}
			<EmptyState compact icon="users" title="Belum ada siswa" description="Masukkan siswa ke rombel ini dulu, lalu terbitkan rapornya." />
		{:else}
			{#if without > 0}
				<div class="mb-4"><Banner tone="warning">{without} siswa belum punya nilai semester ini, jadi tidak ikut dipilih. Isi nilainya di menu Penilaian.</Banner></div>
			{/if}
			{#if open.length === 0}
				<div class="mb-4"><Banner tone="success">Semua rapor di rombel ini sudah terbit.</Banner></div>
			{:else}
				<label class="flex min-h-11 cursor-pointer items-center gap-3 text-sm font-semibold text-slate-900">
					<input type="checkbox" class="size-5 cursor-pointer accent-teal-700" checked={all} disabled={saving} onchange={toggleAll} />
					Pilih semua yang belum terbit
				</label>
			{/if}
			<ul class="divide-y divide-slate-100 border-t border-slate-200">
				{#each list.students as student (student.student_id)}
					{@const done = student.status === "PUBLISHED"}
					<li>
						<label class="flex min-h-11 items-center gap-3 py-2 {done ? '' : 'cursor-pointer'}">
							<input
								type="checkbox"
								class="size-5 accent-teal-700 {done ? 'invisible' : 'cursor-pointer'}"
								checked={chosen.has(student.student_id)}
								disabled={done || saving}
								onchange={() => toggle(student.student_id)}
							/>
							<span class="min-w-0 flex-1">
								<span class="block text-sm font-medium break-words text-slate-900">{student.full_name}</span>
								<span class="block text-xs text-slate-600 tabular-nums">{student.nis ? `${student.nis} · ` : ""}{student.subjects ? `${student.subjects} mapel dinilai` : "Belum ada nilai"}</span>
							</span>
							{#if done}<StatusBadge value="PUBLISHED" />{/if}
						</label>
					</li>
				{/each}
			</ul>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose} disabled={saving}>Batal</Button>
		<Button variant="primary" icon="check" loading={saving} disabled={!chosen.size} onclick={() => void publish()}>{chosen.size ? `Terbitkan ${chosen.size} rapor` : "Terbitkan rapor"}</Button>
	{/snippet}
</Dialog>
