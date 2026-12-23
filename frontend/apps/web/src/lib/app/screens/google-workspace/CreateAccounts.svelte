<script lang="ts">
// Makes Google accounts for many people at once. The proposed addresses can be changed first.
import { onMount } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { session } from "#lib";
import {
	controlClass,
	controlMonoClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	Dialog,
	EmptyState,
	Progress,
} from "../../../shared/ui/index";
import {
	type Candidate,
	CREATE_BATCH,
	chunks,
	errorText,
	gws,
	type Overview,
	type PasswordRow,
	type PersonRole,
	unitChoices,
	unitName,
} from "./api";
import PasswordList from "./PasswordList.svelte";

const {
	overview,
	onClose,
}: { overview: Overview; onClose: (made: number) => void } = $props();
const api = gws(session.client);
const domains = $derived(overview.connection?.domains ?? []);

let role = $state<PersonRole>("STUDENT");
let domain = $state("");
let pattern = $state("");
let again = $state(false);
let people = $state.raw<Candidate[]>([]);
let emails = $state<Record<string, string>>({});
let units = $state.raw<string[]>([]);
let orgUnit = $state("/");
let unitFilter = $state("");
let search = $state("");
let loading = $state(true);
let error = $state<string | null>(null);
const picked = new SvelteSet<string>();

let progress = $state<{ done: number; of: number } | null>(null);
let stopping = $state(false);
let made = $state.raw<PasswordRow[]>([]);
let failed = $state.raw<{ name: string; text: string }[]>([]);
let finished = $state(false);

const unitOptions = $derived(
	[...new Set(people.flatMap((p) => (p.unit ? [p.unit] : [])))].sort((a, b) =>
		a.localeCompare(b, "id", { numeric: true }),
	),
);
const shown = $derived(
	people.filter(
		(p) =>
			(!unitFilter || p.unit === unitFilter) &&
			(!search.trim() ||
				`${p.full_name} ${p.number ?? ""}`
					.toLowerCase()
					.includes(search.trim().toLowerCase())),
	),
);
const allPicked = $derived(
	shown.length > 0 && shown.every((p) => picked.has(p.person_id)),
);
const missing = $derived(
	people.filter(
		(p) => picked.has(p.person_id) && !emails[p.person_id]?.trim(),
	).length,
);

let request = 0;
/** `fresh` drops the choices made for the other role. */
async function load(fresh = false) {
	const mine = ++request;
	loading = true;
	error = null;
	try {
		const list = await api.candidates({
			role,
			domain: fresh ? "" : domain,
			pattern: fresh ? "" : pattern,
			again: again ? "true" : "",
		});
		if (mine !== request) return;
		people = list.items;
		emails = Object.fromEntries(
			list.items.map((p) => [p.person_id, p.email ?? ""]),
		);
		domain = list.domain;
		pattern = list.pattern;
		if (fresh) {
			orgUnit = list.org_unit_path;
			unitFilter = "";
		}
		picked.clear();
	} catch (e) {
		if (mine === request) error = errorText(e, "Daftar orang gagal dimuat.");
	} finally {
		if (mine === request) loading = false;
	}
}

function toggleShown() {
	const add = !allPicked;
	for (const person of shown)
		if (add) picked.add(person.person_id);
		else picked.delete(person.person_id);
}

async function create() {
	const chosen = people.filter((p) => picked.has(p.person_id));
	const passwords: PasswordRow[] = [];
	const problems: { name: string; text: string }[] = [];
	progress = { done: 0, of: chosen.length };
	stopping = false;
	error = null;
	for (const batch of chunks(chosen, CREATE_BATCH)) {
		if (stopping) break;
		try {
			const results = await api.create({
				role,
				org_unit_path: orgUnit,
				items: batch.map((p) => ({
					person_id: p.person_id,
					email: emails[p.person_id]?.trim() ?? "",
				})),
			});
			for (const row of results) {
				if (row.temporary_password)
					passwords.push({
						full_name: row.full_name,
						email: row.email,
						unit: batch.find((p) => p.person_id === row.person_id)?.unit,
						password: row.temporary_password,
					});
				else
					problems.push({
						name: row.full_name,
						text: row.message ?? "Akun gagal dibuat.",
					});
			}
		} catch (e) {
			problems.push(
				...batch.map((p) => ({
					name: p.full_name,
					text: errorText(e, "Akun gagal dibuat."),
				})),
			);
		}
		// Kept after every round, so passwords already made are never lost.
		made = [...passwords];
		failed = [...problems];
		progress = { done: progress.done + batch.length, of: chosen.length };
	}
	progress = null;
	finished = true;
}

function close() {
	if (progress) {
		stopping = true;
		return;
	}
	onClose(made.length);
}

async function chooseRole(next: PersonRole) {
	role = next;
	await load(true);
}

onMount(() => {
	void load(true);
	void api
		.orgUnits()
		.then((found) => {
			units = unitChoices(found, orgUnit);
		})
		.catch(() => undefined);
});
</script>

<Dialog open title="Buat akun Google" size="xl" onClose={close}>
	{#if finished}
		<div class="space-y-4">
			{#if failed.length > 0}
				<Banner tone="warning" title="{failed.length} akun tidak dibuat">
					<ul class="mt-1 max-h-48 space-y-1 overflow-y-auto">{#each failed as row, i (i)}<li><strong>{row.name}</strong>: {row.text}</li>{/each}</ul>
				</Banner>
			{/if}
			{#if made.length > 0}
				<Banner tone="success">{made.length} akun dibuat di Google.</Banner>
				<PasswordList rows={made} fileName="akun-google-{role === 'STUDENT' ? 'siswa' : 'pegawai'}" />
			{/if}
		</div>
	{:else if progress}
		<div class="space-y-3 py-6" role="status">
			<Progress label="Membuat akun: {progress.done} dari {progress.of}" value={progress.done} max={progress.of} />
			<p class="text-sm text-slate-700">{stopping ? "Berhenti setelah ronde ini selesai." : "Biarkan halaman ini terbuka. Kata sandi sementaranya tampil setelah selesai."}</p>
		</div>
	{:else}
		<div class="space-y-4">
			{#if error}
				<Banner tone="danger">
					{error}
					{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
				</Banner>
			{/if}
			<div class="grid gap-3 sm:grid-cols-2">
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Untuk</span>
					<select class={controlClass} value={role} onchange={(e) => void chooseRole(e.currentTarget.value as PersonRole)}>
						<option value="STUDENT">Siswa</option>
						<option value="EMPLOYEE">Pegawai</option>
					</select>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Unit organisasi di Google</span>
					<select class={controlClass} bind:value={orgUnit}>
						{#each units.includes(orgUnit) ? units : [orgUnit, ...units] as path (path)}<option value={path}>{unitName(path)}</option>{/each}
					</select>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Domain</span>
					<select class={controlClass} bind:value={domain} onchange={() => void load()}>
						{#each domains as name (name)}<option value={name}>@{name}</option>{/each}
					</select>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Pola alamat</span>
					<input class={controlMonoClass} bind:value={pattern} onchange={() => void load()} spellcheck="false" autocapitalize="off" aria-describedby="pattern-help" />
					<span id="pattern-help" class="mt-1 block text-xs text-slate-600">Bisa memakai {"{depan}"}, {"{belakang}"}, {"{nama}"}, {"{nomor}"} (NIS atau NIP).</span>
				</label>
			</div>

			<div class="grid gap-3 border-t border-slate-200 pt-4 sm:grid-cols-2">
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Cari orang</span>
					<input class={controlClass} type="search" placeholder="Nama atau nomor induk" bind:value={search} />
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>{role === "STUDENT" ? "Kelas" : "Jabatan"}</span>
					<select class={controlClass} bind:value={unitFilter}>
						<option value="">Semua</option>
						{#each unitOptions as name (name)}<option value={name}>{name}</option>{/each}
					</select>
				</label>
			</div>
			<label class="flex min-h-11 cursor-pointer items-center gap-3 text-sm text-slate-800">
				<input type="checkbox" class="size-5 accent-teal-700" bind:checked={again} onchange={() => void load()} />
				Tampilkan juga yang sudah punya akun
			</label>

			{#if loading}
				<p class="py-8 text-center text-sm text-slate-600" role="status">Memuat daftar orang…</p>
			{:else if people.length === 0 && !error}
				<EmptyState compact icon="check-circle" title={role === "STUDENT" ? "Semua siswa sudah punya akun" : "Semua pegawai sudah punya akun"} description="Atau belum ada data aktif di ruang kerja ini." />
			{:else if shown.length === 0 && !error}
				<EmptyState compact icon="search" title="Tidak ada yang cocok" description="Ubah pencarian atau pilihannya." />
			{:else if shown.length > 0}
				{#if missing > 0}<p class="text-sm text-amber-800" role="status">{missing} orang terpilih belum punya alamat{pattern.includes("{nomor}") ? " karena nomor induknya kosong. Ganti pola alamat, isi alamatnya" : ". Isi alamatnya"}, atau batalkan pilihannya.</p>{/if}
				<div class="overflow-hidden rounded-lg border border-slate-200">
					<label class="flex min-h-11 cursor-pointer items-center gap-3 border-b border-slate-200 bg-slate-50 px-4 text-sm text-slate-800">
						<input type="checkbox" class="size-5 accent-teal-700" checked={allPicked} onchange={toggleShown} />
						Pilih {shown.length} orang yang tampil
					</label>
					<ul class="max-h-96 divide-y divide-slate-200 overflow-y-auto">
						{#each shown as person (person.person_id)}
							<li class="flex flex-wrap items-center gap-x-3 gap-y-1 px-4 py-2 text-sm">
								<label class="flex min-h-11 min-w-0 flex-1 basis-52 cursor-pointer items-center gap-3">
									<input type="checkbox" class="size-5 shrink-0 accent-teal-700" checked={picked.has(person.person_id)} onchange={() => (picked.has(person.person_id) ? picked.delete(person.person_id) : picked.add(person.person_id))} />
									<span class="min-w-0">
										<span class="block truncate font-medium text-slate-900">{person.full_name}</span>
										<span class="block truncate text-slate-600">{[person.number, person.unit].filter(Boolean).join(", ") || "Tanpa nomor induk"}</span>
									</span>
								</label>
								<input class="{controlClass} basis-60 sm:flex-1" type="email" placeholder="Isi alamat email" aria-label="Email untuk {person.full_name}" bind:value={emails[person.person_id]} />
							</li>
						{/each}
					</ul>
				</div>
				{#if people.length >= 1000}<p class="text-xs text-slate-600">Menampilkan 1.000 orang pertama. Yang lain muncul setelah akun ini dibuat.</p>{/if}
			{/if}
		</div>
	{/if}
	{#snippet footer()}
		{#if finished}
			<Button variant="primary" onclick={close}>{made.length > 0 ? "Sudah dicatat, tutup" : "Tutup"}</Button>
		{:else if progress}
			<Button disabled={stopping} onclick={() => (stopping = true)}>Hentikan setelah ronde ini</Button>
		{:else}
			<Button onclick={close}>Batal</Button>
			<Button variant="primary" disabled={picked.size === 0 || missing > 0 || loading} onclick={() => void create()}>{picked.size > 0 ? `Buat ${picked.size} akun` : "Buat akun"}</Button>
		{/if}
	{/snippet}
</Dialog>
