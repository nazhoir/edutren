<script lang="ts">
// Announcements of the institution: everyone reads what is meant for them; whoever publishes
// content also writes and removes them here.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { AnnouncementDto } from "@edutren/api-client";
import { dayDateId } from "../../shared/core/format";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../../shared/ui/form/control";
import { Banner, Button, confirmDialog, Dialog, EmptyState, Icon, PageHeader } from "../../shared/ui/index";

const { home }: { home: string } = $props();

const AUDIENCE: Record<string, string> = {
	SEMUA: "Semua orang",
	GURU: "Guru dan pegawai",
	SISWA: "Siswa",
	WALI: "Wali",
};

let items = $state.raw<AnnouncementDto[] | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let problem = $state<string | null>(null);
let writing = $state(false);
let busy = $state(false);
let formError = $state<string | null>(null);
let title = $state("");
let body = $state("");
let audience = $state("SEMUA");
let pinned = $state(false);

const publishes = $derived(session.isSuperadmin || session.permissions.includes("CONTENT_PUBLISH"));

async function load() {
	error = null;
	try {
		items = await session.client.announcements();
	} catch (e) {
		error = e instanceof Error ? e.message : "Pengumuman gagal dimuat.";
	}
}

async function publish(event: SubmitEvent) {
	event.preventDefault();
	if (busy) return;
	if (!title.trim() || !body.trim()) {
		formError = "Isi judul dan isi pengumuman.";
		return;
	}
	busy = true;
	formError = null;
	try {
		await session.client.publishAnnouncement({ title: title.trim(), body: body.trim(), audience, pinned });
		notice = "Pengumuman terbit dan penerimanya diberi tahu.";
		writing = false;
		title = body = "";
		audience = "SEMUA";
		pinned = false;
		await load();
	} catch (e) {
		formError = e instanceof Error ? e.message : "Pengumuman gagal diterbitkan.";
	} finally {
		busy = false;
	}
}

async function remove(one: AnnouncementDto) {
	if (
		!(await confirmDialog({
			title: `Hapus "${one.title}"?`,
			message: "Pengumuman ini tidak tampil lagi bagi siapa pun.",
			confirmLabel: "Hapus",
			tone: "danger",
		}))
	)
		return;
	problem = null;
	try {
		await session.client.deleteAnnouncement(one.id);
		notice = "Pengumuman dihapus.";
		await load();
	} catch (e) {
		problem = e instanceof Error ? e.message : "Pengumuman gagal dihapus.";
	}
}

onMount(() => void load());
</script>

<svelte:head><title>Pengumuman · Edutren</title></svelte:head>

<PageHeader title="Pengumuman" description={publishes ? "Kabar untuk warga lembaga. Penerimanya mendapat notifikasi." : "Kabar dari lembaga untuk Anda."} icon="megaphone" crumbs={[{ label: "Beranda", href: home }, { label: "Pengumuman" }]}>
	{#snippet actions()}
		{#if publishes}<Button variant="primary" icon="plus" onclick={() => { formError = null; writing = true; }}>Buat pengumuman</Button>{/if}
	{/snippet}
</PageHeader>

<div class="space-y-4">
	{#if notice}<Banner tone="success">{notice}</Banner>{/if}
	{#if problem}<Banner tone="danger">{problem}</Banner>{/if}
	{#if error}
		<ErrorState message={error} onRetry={() => void load()} />
	{:else if !items}
		<LoadingState label="Memuat pengumuman…" />
	{:else if items.length === 0}
		<EmptyState icon="megaphone" title="Belum ada pengumuman" description="Pengumuman dari lembaga tampil di sini." />
	{:else}
		<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
			{#each items as one (one.id)}
				<li class="flex flex-wrap items-start justify-between gap-3 px-4 py-4">
					<div class="min-w-0 flex-1 basis-60">
						<h2 class="flex items-center gap-2 font-semibold break-words text-slate-900">{#if one.pinned}<Icon name="flag" size={15} class="shrink-0 text-teal-800" />{/if}{one.title}</h2>
						<p class="mt-0.5 text-xs text-slate-600">{dayDateId(one.published_at ?? one.created_at)}{publishes ? ` · untuk ${(AUDIENCE[one.audience] ?? one.audience).toLowerCase()}` : ""}{one.pinned ? " · disematkan" : ""}</p>
						<p class="mt-2 max-w-prose text-sm whitespace-pre-line text-slate-800">{one.body}</p>
					</div>
					{#if publishes}<Button icon="trash" label="Hapus pengumuman {one.title}" onclick={() => void remove(one)}>Hapus</Button>{/if}
				</li>
			{/each}
		</ul>
	{/if}
</div>

{#if writing}
	<Dialog open title="Buat pengumuman" onClose={() => { if (!busy) writing = false; }}>
		<form id="announcement-form" class="space-y-4" onsubmit={publish} novalidate>
			{#if formError}<Banner tone="danger">{formError}</Banner>{/if}
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Judul</span>
				<input class={controlClass} maxlength="200" bind:value={title} data-autofocus />
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Isi</span>
				<textarea class={controlClass} rows="6" maxlength="5000" bind:value={body}></textarea>
			</label>
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Untuk</span>
				<select class={controlClass} bind:value={audience}>
					{#each Object.entries(AUDIENCE) as [value, label] (value)}<option {value}>{label}</option>{/each}
				</select>
			</label>
			<label class="flex min-h-11 items-center gap-2 text-sm">
				<input type="checkbox" class="size-4 accent-teal-700" bind:checked={pinned} /> Sematkan di urutan teratas
			</label>
		</form>
		{#snippet footer()}
			<Button disabled={busy} onclick={() => (writing = false)}>Batal</Button>
			<Button variant="primary" loading={busy} onclick={() => (document.getElementById("announcement-form") as HTMLFormElement | null)?.requestSubmit()}>Terbitkan</Button>
		{/snippet}
	</Dialog>
{/if}
