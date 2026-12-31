<script lang="ts">
// The classes of one study plan: tick them, watch the credits, save once.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { viewHref } from "../../../../app/viewSlugs";
import { enumLabel } from "../../../../shared/core/labels";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	EmptyState,
} from "../../../../shared/ui/index";
import { OWN_KRS } from "../../studyPlan";
import {
	changeText,
	creditsOf,
	found,
	type KrsClasses,
	roomText,
	scheduleText,
	whyNot,
} from "./krsClasses";

const {
	row,
	onClose,
	onDone,
	own = false,
}: ActionPanelProps & {
	/** The student works on their own plan, from the portal. */
	own?: boolean;
} = $props();

const uid = $props.id();
const path = $derived(
	`${own ? OWN_KRS : "/higher_ed/krs"}/${encodeURIComponent(String(row.id))}/classes`,
);

let plan = $state<KrsClasses | null>(null);
let error = $state<string | null>(null);
let saving = $state(false);
let search = $state("");
const chosen = new SvelteSet<string>();

const classes = $derived(plan?.classes ?? []);
const shown = $derived(
	found(plan?.editable ? classes : classes.filter((o) => o.chosen), search),
);
const total = $derived(creditsOf(classes, chosen));
const summary = $derived(changeText(classes, chosen));
const over = $derived(plan ? total - plan.max_sks : 0);

async function load() {
	error = null;
	try {
		const { data } = await session.client.apiList<{ data: KrsClasses }>(path);
		chosen.clear();
		for (const one of data.classes) if (one.chosen) chosen.add(one.id);
		plan = data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar kelas gagal dimuat.";
	}
}
onMount(() => void load());

function toggle(id: string) {
	if (!chosen.delete(id)) chosen.add(id);
	error = null;
}

async function close() {
	if (saving) return;
	if (
		summary &&
		!(await confirmDialog({
			title: "Buang perubahan?",
			message: `Belum disimpan: ${summary}.`,
			confirmLabel: "Buang perubahan",
			cancelLabel: "Lanjut memilih",
		}))
	)
		return;
	onClose();
}

async function save() {
	if (!plan) return;
	saving = true;
	error = null;
	try {
		await session.client.apiWrite(path, {
			method: "PUT",
			body: JSON.stringify({ offering_ids: [...chosen] }),
		});
		onDone(`Kelas KRS disimpan: ${summary}. Total ${total} SKS.`);
	} catch (e) {
		error = e instanceof Error ? e.message : "Pilihan kelas gagal disimpan.";
	} finally {
		saving = false;
	}
}
</script>

<Dialog
	open
	size="lg"
	title={plan && !plan.editable ? "Kelas di KRS ini" : "Pilih kelas"}
	description={plan?.title}
	onClose={() => void close()}
>
	{#if !plan}
		{#if error}
			<ErrorState message={error} onRetry={() => void load()} />
		{:else}
			<LoadingState label="Memuat daftar kelas…" />
		{/if}
	{:else}
		{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if !plan.editable}
			<div class="mb-4"><Banner tone="info">KRS ini berstatus {enumLabel(plan.status).toLowerCase()}, jadi kelasnya terkunci. {!own ? "Untuk mengubahnya, kembalikan ke draf lewat Ubah status KRS." : plan.status === "SUBMITTED" ? "Untuk mengubahnya, tarik kembali dulu." : "Untuk mengubahnya, hubungi dosen PA Anda."}</Banner></div>
		{/if}
		{#if classes.length === 0}
			{#if own}
				<EmptyState compact icon="users" title="Belum ada kelas yang dibuka" description="Kelas tampil di sini setelah kampus membukanya untuk program studi Anda." />
			{:else}
			<EmptyState compact icon="users" title="Belum ada kelas yang dibuka" description="Buka kelas kuliah untuk semester dan program studi KRS ini dulu, lalu pilih di sini.">
				<Button href={viewHref("academic", "kelas-kuliah")}>Buka Kelas kuliah</Button>
			</EmptyState>
			{/if}
		{:else}
			<div class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
				<p class="text-sm text-slate-700">
					{#if plan.last_gpa !== null}IPS terakhir {plan.last_gpa.toFixed(2).replace(".", ",")}, batas {plan.max_sks} SKS.{:else}Batas {plan.max_sks} SKS semester ini.{/if}
				</p>
				<p class="text-sm font-semibold tabular-nums {over > 0 ? 'text-red-700' : 'text-slate-900'}" aria-live="polite">{total} dari {plan.max_sks} SKS</p>
			</div>
			<p class="mt-1 text-sm text-slate-700">Dosen PA: {plan.advisor_name ?? "belum ditetapkan"}</p>
			{#if over > 0}
				<div class="mt-3"><Banner tone="warning">Lebih {over} SKS dari batas. Lepas sebagian kelas dulu.</Banner></div>
			{/if}
			{#if plan.editable && classes.some((one) => one.missing_prerequisite)}
				<p class="mt-3 text-sm text-slate-700">
					Prasyaratnya sudah lulus sebelum memakai Edutren? Minta bagian akademik {#if own}mencatatnya.{:else}mencatatnya di <a class="font-medium text-teal-700 underline" href={viewHref("academic", "mk-lulus")}>Mata kuliah yang sudah lulus</a>.{/if}
				</p>
			{/if}
			{#if classes.length > 6}
				<input
					type="search"
					class="{controlClass} mt-3"
					aria-label="Cari mata kuliah, kode, atau dosen"
					placeholder="Cari mata kuliah, kode, atau dosen…"
					bind:value={search}
				/>
			{/if}
			<ul class="mt-3 divide-y divide-slate-100 border-t border-slate-200">
				{#each shown as one (one.id)}
					{@const reason = plan.editable ? whyNot(one, classes, chosen, plan.max_sks) : null}
					<li>
						<label class="flex min-h-11 items-start gap-3 py-3 {plan.editable && !reason ? 'cursor-pointer hover:bg-slate-50' : ''}">
							{#if plan.editable}
								<input
									type="checkbox"
									class="mt-0.5 size-5 shrink-0 accent-teal-700"
									checked={chosen.has(one.id)}
									disabled={!!reason || saving}
									aria-describedby={`${uid}-${one.id}`}
									onchange={() => toggle(one.id)}
								/>
							{/if}
							<span class="min-w-0 flex-1">
								<span class="block text-sm font-medium break-words text-slate-900">{one.course_name} · Kelas {one.class_code}</span>
								<span class="block text-xs text-slate-600" id={`${uid}-${one.id}`}>
									{[
										one.course_code,
										one.semester_no ? `Semester ${one.semester_no}` : "",
										one.lecturer_name ?? "Dosen belum diisi",
										scheduleText(one) || "Jadwal belum diisi",
										roomText(one.room),
									].filter(Boolean).join(" · ")}
								</span>
								{#if reason}
									<span class="mt-0.5 block text-xs font-medium text-slate-700">{reason}</span>
								{/if}
								{#if one.missing_prerequisite && plan.editable && chosen.has(one.id)}
									<span class="mt-0.5 block text-xs font-medium text-red-700">Prasyarat {one.missing_prerequisite} belum lulus. Lepas kelas ini dulu.</span>
								{/if}
							</span>
							<span class="shrink-0 text-right text-xs text-slate-600 tabular-nums">
								<span class="block text-sm font-semibold text-slate-900">{one.credits} SKS</span>
								{one.taken} dari {one.capacity} kursi
							</span>
						</label>
					</li>
				{:else}
					<li class="py-6 text-center text-sm text-slate-600">{search.trim() ? "Kelas tidak ditemukan." : "KRS ini belum memuat kelas."}</li>
				{/each}
			</ul>
		{/if}
	{/if}
	{#snippet footer()}
		{#if summary}<p class="mr-auto w-full self-center text-sm text-slate-700 sm:w-auto" aria-live="polite">{summary}</p>{/if}
		<Button onclick={() => void close()} disabled={saving}>{summary ? "Batal" : "Tutup"}</Button>
		{#if plan?.editable && classes.length > 0}
			<Button variant="primary" icon="save" loading={saving} disabled={!summary || over > 0} onclick={() => void save()}>Simpan kelas</Button>
		{/if}
	{/snippet}
</Dialog>
