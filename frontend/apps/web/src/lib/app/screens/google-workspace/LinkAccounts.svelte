<script lang="ts">
// Brings addresses that already exist at Google under Edutren, each tied to its owner.
import { onMount } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { session } from "#lib";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	Dialog,
	EmptyState,
	StatusBadge,
} from "../../../shared/ui/index";
import {
	chunks,
	type DirectoryEntry,
	errorText,
	gws,
	LINK_BATCH,
	type PersonRole,
} from "./api";

const { onClose }: { onClose: (linked: number) => void } = $props();
const api = gws(session.client);

interface Owner {
	person_id: string | null;
	role: PersonRole | null;
	label: string;
}
const SHARED: Owner = {
	person_id: null,
	role: null,
	label: "Alamat bersama, tanpa pemilik",
};

let entries = $state.raw<DirectoryEntry[]>([]);
let nextPage = $state<string | null>(null);
let q = $state("");
let loading = $state(true);
let error = $state<string | null>(null);
let failed = $state.raw<Record<string, string>>({});
let linked = $state(0);
let saving = $state(false);
/** Google account → who it belongs to; only these are linked. */
const chosen = new SvelteMap<string, Owner>();

let choosing = $state<string | null>(null);
let personQuery = $state("");
let personRole = $state<PersonRole>("STUDENT");
let found = $state.raw<Owner[]>([]);
let searching = $state(false);
let personError = $state<string | null>(null);

const suggestionOf = (entry: DirectoryEntry): Owner | null =>
	entry.suggested_person_id
		? {
				person_id: entry.suggested_person_id,
				role: entry.suggested_role,
				label: entry.suggested_label ?? entry.full_name,
			}
		: null;
const suggested = $derived(
	entries.filter(
		(e) => e.suggested_person_id && !chosen.has(e.google_user_id),
	),
);

let request = 0;
async function load(page = "") {
	const mine = ++request;
	loading = true;
	error = null;
	try {
		const res = await api.directory({ q: q.trim(), page });
		if (mine !== request) return;
		entries = page ? [...entries, ...res.items] : res.items;
		nextPage = res.next_page;
	} catch (e) {
		if (mine === request)
			error = errorText(e, "Daftar akun di Google gagal dimuat.");
	} finally {
		if (mine === request) loading = false;
	}
}

function openChooser(entry: DirectoryEntry) {
	choosing = entry.google_user_id;
	personQuery = "";
	found = [];
	personError = null;
}

let timer: ReturnType<typeof setTimeout> | undefined;
function searchPeople() {
	clearTimeout(timer);
	if (personQuery.trim().length < 2) {
		found = [];
		return;
	}
	timer = setTimeout(async () => {
		searching = true;
		personError = null;
		try {
			const list = await api.candidates({
				role: personRole,
				q: personQuery.trim(),
				again: "true",
			});
			found = list.items.slice(0, 20).map((p) => ({
				person_id: p.person_id,
				role: personRole,
				label: [p.full_name, p.unit ?? p.number].filter(Boolean).join(", "),
			}));
		} catch (e) {
			personError = errorText(e, "Orang gagal dicari.");
		} finally {
			searching = false;
		}
	}, 300);
}

function choose(owner: Owner) {
	if (choosing) chosen.set(choosing, owner);
	choosing = null;
}

async function save() {
	saving = true;
	error = null;
	failed = {};
	const problems: Record<string, string> = {};
	try {
		for (const batch of chunks([...chosen], LINK_BATCH)) {
			const res = await api.link(
				batch.map(([google_user_id, owner]) => ({
					google_user_id,
					person_id: owner.person_id,
					role: owner.role,
				})),
			);
			linked += res.linked;
			for (const row of res.failed) problems[row.google_user_id] = row.message;
			for (const [id] of batch) if (!problems[id]) chosen.delete(id);
		}
		failed = problems;
		if (Object.keys(problems).length === 0) onClose(linked);
		else await load();
	} catch (e) {
		error = errorText(e, "Akun gagal ditautkan.");
	} finally {
		saving = false;
	}
}

onMount(() => {
	void load();
	return () => clearTimeout(timer);
});
</script>

<Dialog open title="Tautkan akun lama" description="Pilih pemilik untuk email yang sudah ada di Google. Kata sandi dan isinya tidak berubah." size="lg" onClose={() => onClose(linked)}>
	<div class="space-y-4">
		{#if error}
			<Banner tone="danger">
				{error}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{/if}
		{#if Object.keys(failed).length > 0}<Banner tone="warning">{linked} akun ditautkan, {Object.keys(failed).length} belum. Penyebabnya tertulis di bawah emailnya.</Banner>{/if}
		<form class="flex items-end gap-2" onsubmit={(e) => { e.preventDefault(); void load(); }}>
			<label class="{fieldLabelClass} min-w-0 flex-1">
				<span class={fieldLabelTextClass}>Cari di Google</span>
				<input class={controlClass} type="search" placeholder="Nama atau awal email" bind:value={q} />
			</label>
			<Button type="submit">Cari akun</Button>
		</form>
		{#if suggested.length > 0}
			<Button icon="check" onclick={() => { for (const e of suggested) { const owner = suggestionOf(e); if (owner) chosen.set(e.google_user_id, owner); } }}>Terima {suggested.length} pemilik yang namanya sama</Button>
		{/if}
		{#if loading && entries.length === 0}
			<p class="py-8 text-center text-sm text-slate-600" role="status">Memuat akun dari Google…</p>
		{:else if entries.length === 0 && !error}
			<EmptyState compact icon="search" title="Tidak ada akun yang perlu ditautkan" description={nextPage ? "Halaman ini sudah ditautkan semua. Lanjutkan ke berikutnya." : "Semua akun yang cocok sudah ada di Edutren, atau berada di luar wewenang lembaga ini."} />
		{:else}
			<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200">
				{#each entries as entry (entry.google_user_id)}
					{@const owner = chosen.get(entry.google_user_id)}
					<li class="space-y-2 px-4 py-3 text-sm">
						<div class="flex flex-wrap items-center gap-x-4 gap-y-2">
							<div class="min-w-0 flex-1 basis-56">
								<p class="font-medium text-slate-900">{entry.full_name || "Tanpa nama"} {#if entry.suspended}<StatusBadge value="SUSPENDED" tone="warning" label="Ditangguhkan" />{/if}</p>
								<p class="break-all text-slate-600">{entry.email}</p>
							</div>
							{#if owner}
								<span class="min-w-0 text-slate-800">Pemilik: <strong class="font-medium">{owner.label}</strong></span>
								<Button variant="ghost" label="Batalkan {entry.email}" onclick={() => chosen.delete(entry.google_user_id)}>Batalkan</Button>
							{:else}
								<Button label="Pilih pemilik {entry.email}" onclick={() => openChooser(entry)}>Pilih pemilik</Button>
							{/if}
						</div>
						{#if failed[entry.google_user_id]}<p class="text-rose-700" role="alert">{failed[entry.google_user_id]}</p>{/if}
						{#if choosing === entry.google_user_id}
							{@const suggestion = suggestionOf(entry)}
							<div class="space-y-3 rounded-md bg-slate-50 p-3">
								<div class="flex flex-wrap gap-2">
									{#if suggestion}<Button icon="check" onclick={() => choose(suggestion)}>{suggestion.label}</Button>{/if}
									<Button onclick={() => choose(SHARED)}>Ini alamat bersama</Button>
									<Button variant="ghost" onclick={() => (choosing = null)}>Tutup</Button>
								</div>
								<div class="grid gap-2 sm:grid-cols-[10rem_1fr]">
									<label class={fieldLabelClass}>
										<span class={fieldLabelTextClass}>Cari di antara</span>
										<select class={controlClass} bind:value={personRole} onchange={searchPeople}><option value="STUDENT">Siswa</option><option value="EMPLOYEE">Pegawai</option></select>
									</label>
									<label class={fieldLabelClass}>
										<span class={fieldLabelTextClass}>Nama atau nomor induk</span>
										<input class={controlClass} type="search" bind:value={personQuery} oninput={searchPeople} />
									</label>
								</div>
								{#if personError}<p class="text-rose-700" role="alert">{personError}</p>
								{:else if searching}<p class="text-slate-600" role="status">Mencari…</p>
								{:else if found.length > 0}
									<ul class="divide-y divide-slate-200 rounded-md border border-slate-200 bg-white">
										{#each found as person (person.person_id)}
											<li><button type="button" class="min-h-11 w-full cursor-pointer px-3 text-left hover:bg-slate-50" onclick={() => choose(person)}>{person.label}</button></li>
										{/each}
									</ul>
								{:else if personQuery.trim().length >= 2}<p class="text-slate-600">Tidak ada yang cocok.</p>{/if}
							</div>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
		{#if nextPage}<div class="text-center"><Button {loading} onclick={() => void load(nextPage ?? "")}>Tampilkan akun berikutnya</Button></div>{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => onClose(linked)}>{linked > 0 ? "Tutup" : "Batal"}</Button>
		<Button variant="primary" disabled={chosen.size === 0} loading={saving} onclick={() => void save()}>{chosen.size > 0 ? `Tautkan ${chosen.size} akun` : "Tautkan akun"}</Button>
	{/snippet}
</Dialog>
