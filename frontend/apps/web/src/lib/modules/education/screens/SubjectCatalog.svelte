<script lang="ts">
// Subject catalog by curriculum. A Foundation picks subjects for its institutions, a
// standalone institution picks for itself, an institution under a Foundation only reads.
import { onMount } from "svelte";
import { SvelteSet } from "svelte/reactivity";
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
	PageHeader,
	StatusBadge,
	Tabs,
} from "../../../shared/ui/index";
import { viewHref } from "../../../app/viewSlugs";
import {
	type AdoptResult,
	adoptMessage,
	type CatalogItem,
	choices,
	type DistributedSubject,
	type Distribution,
	FRAMEWORK_LABEL,
	groupByCluster,
	hoursText,
	type InstitutionOption,
	matches,
	STAGE_LABEL,
} from "./subjectCatalog";

const { code }: { code: string; viewKey: string } = $props();

const context = $derived(session.activeContext);
const foundation = $derived(context?.scope_type === "FOUNDATION");
const managed = $derived(
	context?.scope_type === "INSTITUTION" && !!context.foundation_id,
);
const canWrite = $derived(
	!managed &&
		session.mayWrite("academic", "post", "academic/subject-catalog/adopt") &&
		(session.isSuperadmin || session.permissions.includes("ACADEMIC_WRITE")),
);

let items = $state<CatalogItem[]>([]);
let institutions = $state<InstitutionOption[]>([]);
let subjects = $state<DistributedSubject[]>([]);
// Universities and course centres have no school subjects screen.
const schools = $derived(
	institutions.filter((i) =>
		["FORMAL", "PESANTREN", "DINIYAH"].includes(i.category),
	),
);
let loading = $state(true);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let tab = $state("catalog");

let filter = $state({
	framework: "MERDEKA",
	stage: "",
	phase: "",
	cluster: "",
	group: "",
	search: "",
});
const picked = new SvelteSet<string>();

const byFramework = $derived(
	items.filter(
		(i) =>
			(!filter.framework || i.framework === filter.framework) &&
			(!filter.stage || i.stage === filter.stage),
	),
);
const phaseChoices = $derived(choices(byFramework, (i) => i.phases));
const clusterChoices = $derived(choices(byFramework, (i) => i.cluster));
const groupChoices = $derived(choices(byFramework, (i) => i.group));
const shown = $derived(items.filter((i) => matches(i, filter)));
const groups = $derived(groupByCluster(shown));
// A Foundation may pick a chosen subject again to show it in more institutions.
const pickable = (item: CatalogItem) => foundation || !item.subject_id;
const shownPickable = $derived(shown.filter(pickable));
const allShownPicked = $derived(
	shownPickable.length > 0 && shownPickable.every((i) => picked.has(i.key)),
);

/** Values that the new curriculum or stage does not have would leave an empty list. */
function narrow() {
	if (!phaseChoices.includes(filter.phase)) filter.phase = "";
	if (!clusterChoices.includes(filter.cluster)) filter.cluster = "";
	if (!groupChoices.includes(filter.group)) filter.group = "";
}

function toggleShown() {
	const add = !allShownPicked;
	for (const item of shownPickable) {
		if (add) picked.add(item.key);
		else picked.delete(item.key);
	}
}

const message = (e: unknown, fallback: string) =>
	e instanceof Error ? e.message : fallback;

async function load() {
	loading = true;
	loadError = null;
	try {
		const [catalog, distribution] = await Promise.all([
			session.client.apiList<{ data?: CatalogItem[] }>(
				"/academic/subject-catalog",
			),
			foundation
				? session.client.apiList<{ data: Distribution }>(
						"/academic/subjects/distribution",
					)
				: Promise.resolve(null),
		]);
		items = catalog.data ?? [];
		institutions = distribution?.data.institutions ?? [];
		subjects = distribution?.data.subjects ?? [];
	} catch (e) {
		loadError = message(e, "Katalog mapel gagal dimuat.");
	} finally {
		loading = false;
	}
}

// One dialog chooses institutions, for newly picked subjects or for one existing subject.
let chooser = $state<{ subject: DistributedSubject | null } | null>(null);
let everywhere = $state(true);
let chosen = $state<string[]>([]);
let saving = $state(false);
let dialogError = $state<string | null>(null);

function openChooser(subject: DistributedSubject | null) {
	chooser = { subject };
	everywhere = subject ? subject.shown_in === "ALL" : true;
	chosen = subject ? [...subject.institution_ids] : [];
	dialogError = null;
}

async function adopt() {
	saving = true;
	error = null;
	notice = null;
	dialogError = null;
	try {
		const res = await session.client.apiWrite<AdoptResult>(
			"/academic/subject-catalog/adopt",
			{
				method: "POST",
				body: JSON.stringify({
					keys: [...picked],
					all_institutions: foundation ? everywhere : true,
					institution_ids: foundation && !everywhere ? chosen : [],
				}),
			},
		);
		notice = adoptMessage(res.data);
		picked.clear();
		chooser = null;
		await load();
	} catch (e) {
		const text = message(e, "Mapel gagal ditambahkan.");
		if (chooser) dialogError = text;
		else error = text;
	} finally {
		saving = false;
	}
}

async function saveInstitutions(subject: DistributedSubject) {
	saving = true;
	dialogError = null;
	notice = null;
	try {
		await session.client.apiWrite(
			`/academic/subjects/${subject.id}/institutions`,
			{
				method: "PUT",
				body: JSON.stringify({
					all_institutions: everywhere,
					institution_ids: everywhere ? [] : chosen,
				}),
			},
		);
		notice = `Lembaga untuk ${subject.name} diperbarui.`;
		chooser = null;
		await load();
	} catch (e) {
		dialogError = message(e, "Pilihan lembaga gagal disimpan.");
	} finally {
		saving = false;
	}
}

let subjectSearch = $state("");
const shownSubjects = $derived.by(() => {
	const q = subjectSearch.trim().toLowerCase();
	return subjects.filter(
		(s) =>
			!q ||
			s.name.toLowerCase().includes(q) ||
			s.code.toLowerCase().includes(q),
	);
});

function shownInText(subject: DistributedSubject): string {
	if (subject.shown_in === "ALL") return "Semua lembaga";
	const names = institutions
		.filter((i) => subject.institution_ids.includes(i.id))
		.map((i) => i.name);
	return names.length > 0
		? names.join(", ")
		: "Belum tampil di lembaga mana pun";
}

const subjectFacts = (s: DistributedSubject) =>
	[
		s.code,
		s.framework_type && (FRAMEWORK_LABEL[s.framework_type] ?? s.framework_type),
		s.stage && (STAGE_LABEL[s.stage] ?? s.stage),
		s.phases && `Fase ${s.phases.replaceAll(",", ", ")}`,
		s.subject_group,
	]
		.filter(Boolean)
		.join(" · ");

onMount(() => void load());
</script>

{#snippet select(label: string, value: string, options: [string, string][], change: (v: string) => void)}
	<label class={fieldLabelClass}>
		<span class={fieldLabelTextClass}>{label}</span>
		<select class={controlClass} {value} onchange={(e) => change(e.currentTarget.value)}>
			<option value="">Semua</option>
			{#each options as [v, text] (v)}<option value={v}>{text}</option>{/each}
		</select>
	</label>
{/snippet}

<div class="space-y-4">
	<PageHeader
		title="Katalog mapel"
		description={foundation
			? "Pilih mapel dari kurikulum nasional, lalu tentukan lembaga yang menampilkannya."
			: "Daftar mapel Kurikulum Merdeka dan Kurikulum 2013 beserta fase, kelompok, dan jam pelajarannya."}
		icon="book-open"
	>
		{#snippet actions()}
			<Button href={viewHref(code, "mapel")}>Tambah mapel sendiri</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
	{#if managed}
		<Banner tone="info">Mapel dari katalog dipilih oleh Yayasan. Yang bertanda "Dipakai" sudah tampil di lembaga ini. Mapel khas lembaga dapat ditambahkan sendiri di daftar Mata pelajaran.</Banner>
	{/if}

	{#if loading && items.length === 0}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat katalog mapel…</p>
	{:else if loadError}
		<Banner tone="danger" title="Katalog mapel gagal dimuat">
			{loadError}
			{#snippet actions()}<Button size="sm" onclick={() => void load()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else}
		{#if foundation}
			<Tabs
				label="Bagian katalog mapel"
				active={tab}
				onChange={(k) => (tab = k)}
				tabs={[
					{ key: "catalog", label: "Katalog" },
					{ key: "chosen", label: "Mapel Yayasan", count: subjects.length },
				]}
			/>
		{/if}

		{#if tab === "catalog"}
			<div class="grid grid-cols-2 gap-3 lg:grid-cols-3">
				{@render select("Kurikulum", filter.framework, [["MERDEKA", "Kurikulum Merdeka"], ["K13", "Kurikulum 2013"]], (v) => { filter.framework = v; narrow(); })}
				{@render select("Jenjang", filter.stage, ["SD", "SMP", "SMA", "SMK"].map((s) => [s, STAGE_LABEL[s] ?? s]), (v) => { filter.stage = v; narrow(); })}
				{#if phaseChoices.length > 0}
					{@render select("Fase", filter.phase, phaseChoices.map((p) => [p, `Fase ${p}`]), (v) => (filter.phase = v))}
				{/if}
				{@render select("Rumpun", filter.cluster, clusterChoices.map((c) => [c, c]), (v) => (filter.cluster = v))}
				{@render select("Kelompok", filter.group, groupChoices.map((g) => [g, g]), (v) => (filter.group = v))}
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Cari</span>
					<input class={controlClass} type="search" placeholder="Nama atau kode mapel" bind:value={filter.search} />
				</label>
			</div>

			<div class="flex min-h-11 flex-wrap items-center justify-between gap-2">
				<p class="text-sm text-slate-700" aria-live="polite">{shown.length} mapel</p>
				{#if canWrite && shownPickable.length > 0}
					<Button size="md" variant="ghost" onclick={toggleShown}>{allShownPicked ? "Batalkan pilihan yang tampil" : `Pilih ${shownPickable.length} mapel yang tampil`}</Button>
				{/if}
			</div>

			{#if groups.length === 0}
				<EmptyState icon="search" title="Tidak ada mapel yang cocok" description="Longgarkan saringan atau periksa ejaan pencarian." />
			{:else}
				{#each groups as group (group.cluster)}
					<section>
						<h2 class="mb-2 text-sm font-semibold text-slate-900">{group.cluster}</h2>
						<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
							{#each group.items as item (item.key)}
								{@const selectable = canWrite && pickable(item)}
								<li>
									<label class="flex min-h-11 items-start gap-3 px-4 py-3 {selectable ? 'cursor-pointer hover:bg-slate-50' : ''}">
										{#if canWrite}
											<input type="checkbox" class="mt-0.5 size-5 shrink-0 accent-teal-700 disabled:cursor-not-allowed" disabled={!selectable} checked={picked.has(item.key)} onchange={() => (picked.has(item.key) ? picked.delete(item.key) : picked.add(item.key))} />
										{/if}
										<span class="min-w-0 flex-1">
											<span class="flex flex-wrap items-center gap-2">
												<span class="font-medium text-slate-900">{item.name}</span>
												{#if item.subject_id}<StatusBadge value="ADOPTED" tone="success" label="Dipakai" />{/if}
											</span>
											<span class="block text-sm text-slate-600">
												{[item.code, filter.framework ? null : FRAMEWORK_LABEL[item.framework], STAGE_LABEL[item.stage], item.phases.length > 0 ? `Fase ${item.phases.join(", ")}` : null, item.group, hoursText(item.grade_hours)].filter(Boolean).join(" · ")}
											</span>
											{#if item.note}<span class="block text-sm text-slate-600">{item.note}</span>{/if}
											<span class="block text-xs text-slate-600">Sumber: {item.source}</span>
										</span>
									</label>
								</li>
							{/each}
						</ul>
					</section>
				{/each}
				<p class="text-xs text-slate-600">Rumpun adalah pengelompokan Edutren untuk memudahkan pencarian, bukan istilah dari peraturan.</p>
			{/if}

			{#if picked.size > 0}
				<div class="sticky bottom-0 z-10 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-300 bg-white p-3" role="region" aria-label="Mapel terpilih">
					<p class="text-sm font-medium text-slate-900">{picked.size} mapel dipilih</p>
					<div class="flex flex-wrap gap-2">
						<Button onclick={() => picked.clear()}>Batalkan pilihan</Button>
						{#if foundation}
							<Button variant="primary" onclick={() => openChooser(null)}>Pilih lembaga</Button>
						{:else}
							<Button variant="primary" loading={saving} onclick={() => void adopt()}>Tambahkan ke mapel lembaga</Button>
						{/if}
					</div>
				</div>
			{/if}
		{:else}
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Cari mapel Yayasan</span>
				<input class={controlClass} type="search" placeholder="Nama atau kode mapel" bind:value={subjectSearch} />
			</label>
			{#if subjects.length === 0}
				<EmptyState icon="book" title="Yayasan belum memilih mapel" description="Pilih dari katalog atau tambahkan mapel sendiri. Lembaga baru melihat mapel setelah dipilihkan di sini.">
					{#if canWrite}<Button variant="primary" onclick={() => (tab = "catalog")}>Buka katalog</Button>{/if}
				</EmptyState>
			{:else if shownSubjects.length === 0}
				<p class="py-6 text-center text-sm text-slate-600">Tidak ada mapel Yayasan yang cocok dengan pencarian.</p>
			{:else}
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each shownSubjects as subject (subject.id)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<div class="min-w-0 flex-1 basis-60">
								<p class="font-medium text-slate-900">{subject.name}</p>
								<p class="text-sm text-slate-600">{subjectFacts(subject)}</p>
								<p class="text-sm text-slate-800">{shownInText(subject)}</p>
							</div>
							{#if canWrite}<Button label="Atur lembaga untuk {subject.name}" onclick={() => openChooser(subject)}>Atur lembaga</Button>{/if}
						</li>
					{/each}
				</ul>
			{/if}
		{/if}
	{/if}
</div>

{#if chooser}
	{@const subject = chooser.subject}
	<Dialog
		open
		title={subject ? `Lembaga untuk ${subject.name}` : `Tampilkan ${picked.size} mapel di lembaga`}
		onClose={() => (chooser = null)}
	>
		<fieldset class="space-y-2">
			<legend class="mb-2 text-sm font-medium text-slate-800">Tampil di</legend>
			<label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-md border border-slate-300 px-3 text-sm">
				<input type="radio" class="size-4 accent-teal-700" name="shown-in" checked={everywhere} onchange={() => (everywhere = true)} />
				Semua lembaga, termasuk yang dibuat nanti
			</label>
			<label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-md border border-slate-300 px-3 text-sm">
				<input type="radio" class="size-4 accent-teal-700" name="shown-in" checked={!everywhere} onchange={() => (everywhere = false)} />
				Lembaga tertentu
			</label>
		</fieldset>
		{#if !everywhere}
			<fieldset class="mt-4">
				<legend class="mb-2 text-sm font-medium text-slate-800">Pilih lembaga</legend>
				<ul class="max-h-72 divide-y divide-slate-200 overflow-y-auto rounded-md border border-slate-200">
					{#each schools as i (i.id)}
						<li>
							<label class="flex min-h-11 cursor-pointer items-center gap-3 px-3 text-sm hover:bg-slate-50">
								<input type="checkbox" class="size-5 accent-teal-700" checked={chosen.includes(i.id)} onchange={() => (chosen = chosen.includes(i.id) ? chosen.filter((c) => c !== i.id) : [...chosen, i.id])} />
								{i.name}
							</label>
						</li>
					{:else}
						<li class="px-3 py-3 text-sm text-slate-600">Yayasan ini belum punya sekolah, pesantren, atau madrasah.</li>
					{/each}
				</ul>
			</fieldset>
			{#if !subject}
				<p class="mt-2 text-sm text-slate-600">Mapel yang sudah tampil di lembaga lain tetap tampil di sana.</p>
			{/if}
		{/if}
		{#if dialogError}<p class="mt-3 text-sm text-rose-700" role="alert">{dialogError}</p>{/if}
		{#snippet footer()}
			<Button onclick={() => (chooser = null)}>Batal</Button>
			<Button
				variant="primary"
				loading={saving}
				reason={!subject && !everywhere && chosen.length === 0 ? "Pilih minimal satu lembaga." : null}
				onclick={() => void (subject ? saveInstitutions(subject) : adopt())}
			>
				{subject ? "Simpan lembaga" : "Tambahkan mapel"}
			</Button>
		{/snippet}
	</Dialog>
{/if}
