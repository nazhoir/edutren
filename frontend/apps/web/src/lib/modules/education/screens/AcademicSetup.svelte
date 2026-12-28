<script lang="ts">
// Overview screen for `/modules/academic/settings` (`academic/setup`).
// Summarises the active academic year, active semester/period, and readiness
// counts of academic master data with direct links to each owning screen,
// without duplicating the academic year CRUD form.
import { session } from "#lib";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { dateId } from "../../../shared/core/format";
import type { Row } from "../../../shared/core/index";
import { moduleByCode, type ViewConfig } from "../../index";
import {
	Banner,
	Button,
	EmptyState,
	Icon,
	PageHeader,
	StatusBadge,
} from "../../../shared/ui/index";
import { httpApiAdapter, staffReadEndpointForTable } from "../../../app/adapter";
import { routeAllows } from "../../../app/capabilities";
import {
	foundationManagedInContext,
	liveViewLabel,
	viewAllowedInContext,
} from "../../../app/shell/liveNav";
import { viewHref } from "../../../app/viewSlugs";

interface Props {
	code: string;
	viewKey: string;
	portal?: boolean;
}

const { code, viewKey, portal = false }: Props = $props();

const SETUP_KEYS = [
	"tahun-ajaran",
	"periode",
	"mapel",
	"tingkat",
	"peminatan",
	"kurikulum",
	"rombel",
	"ruang",
	"agenda",
] as const;

interface SectionState {
	key: string;
	view: ViewConfig;
	label: string;
	href: string;
	count: number | null;
	hasMore: boolean;
	error: string | null;
}

const mod = $derived(moduleByCode(code));
const category = $derived(session.activeContext?.institution_category ?? null);
const scopeType = $derived(session.activeContext?.scope_type ?? null);
const selfView = $derived(mod?.views.find((v) => v.key === viewKey));
const yearsView = $derived(mod?.views.find((v) => v.key === "tahun-ajaran"));
const periodsView = $derived(mod?.views.find((v) => v.key === "periode"));
const foundationManaged = $derived(
	foundationManagedInContext(
		yearsView,
		scopeType,
		session.activeContext?.foundation_id,
	),
);

const setupViews = $derived.by(() => {
	const all = mod?.views ?? [];
	const result: ViewConfig[] = [];
	for (const key of SETUP_KEYS) {
		const found = all.find(
			(v) =>
				v.key === key &&
				!v.hidden &&
				!v.custom &&
				viewAllowedInContext(v, category, scopeType),
		);
		if (!found) continue;
		const ep = staffReadEndpointForTable(found.table, found.module ?? code);
		if (!ep || !routeAllows(ep, "get")) continue;
		result.push(found);
	}
	return result;
});

let loading = $state(true);
let sections = $state<SectionState[]>([]);
let activeYear = $state<Row | null>(null);
let activePeriod = $state<Row | null>(null);
let loadError = $state<string | null>(null);
let seq = 0;

function formatCount(section: SectionState): string {
	if (section.count === null) return "Gagal dimuat";
	return section.hasMore ? `${section.count}+` : String(section.count);
}

function formatRange(row: Row): string {
	const start = row.starts_on ? dateId(row.starts_on) : "";
	const end = row.ends_on ? dateId(row.ends_on) : "";
	if (start && end) return `${start} s.d. ${end}`;
	return start || end || "Rentang tanggal belum diisi";
}

async function load() {
	const current = ++seq;
	const views = setupViews;
	loading = true;
	loadError = null;
	if (views.length === 0) {
		sections = [];
		activeYear = null;
		activePeriod = null;
		loading = false;
		return;
	}

	const results = await Promise.allSettled(
		views.map(async (view) => {
			const res = await httpApiAdapter.listRows(view, { limit: 100 });
			return { view, items: res.items, hasMore: Boolean(res.nextCursor) };
		}),
	);
	if (current !== seq) return;

	let foundYear: Row | null = null;
	let foundPeriod: Row | null = null;
	let failedCount = 0;
	const nextSections: SectionState[] = [];

	results.forEach((outcome, index) => {
		const view = views[index];
		const label = liveViewLabel(view, category);
		const href = viewHref(code, view.key);
		if (outcome.status === "fulfilled") {
			const { items, hasMore } = outcome.value;
			if (view.key === "tahun-ajaran") {
				foundYear = items.find((r) => r.status === "ACTIVE") ?? null;
			}
			if (view.key === "periode") {
				foundPeriod = items.find((r) => Boolean(r.is_active)) ?? null;
			}
			nextSections.push({
				key: view.key,
				view,
				label,
				href,
				count: items.length,
				hasMore,
				error: null,
			});
		} else {
			failedCount += 1;
			nextSections.push({
				key: view.key,
				view,
				label,
				href,
				count: null,
				hasMore: false,
				error:
					outcome.reason instanceof Error
						? outcome.reason.message
						: "Data tidak dapat dimuat.",
			});
		}
	});

	sections = nextSections;
	activeYear = foundYear;
	activePeriod = foundPeriod;
	if (failedCount === views.length) {
		loadError = "Ringkasan pengaturan akademik gagal dimuat. Coba muat ulang.";
	}
	loading = false;
}

$effect(() => {
	void code;
	void viewKey;
	void setupViews;
	void load();
});

const readyCount = $derived(
	sections.filter((s) => (s.count ?? 0) > 0).length,
);
const yearHref = $derived(
	yearsView ? viewHref(code, yearsView.key) : null,
);
const periodHref = $derived(
	periodsView ? viewHref(code, periodsView.key) : null,
);
</script>

<svelte:head>
	<title>{selfView?.label ?? "Pengaturan akademik"} · {mod?.label ?? "Modul"} · Edutren</title>
</svelte:head>

<div class="space-y-5">
	<PageHeader
		title={selfView?.label ?? "Pengaturan akademik"}
		description={selfView?.description ??
			"Ringkasan tahun ajaran aktif, semester aktif, dan kesiapan struktur akademik beserta tautan ke halaman pengelolaannya."}
		icon={selfView?.icon ?? "settings"}
		crumbs={portal
			? []
			: [
					homeCrumb(),
					{ label: mod?.label ?? code, href: `/modules/${code}` },
					{ label: selfView?.label ?? "Pengaturan akademik" },
				]}
	>
		{#snippet actions()}
			<Button size="sm" variant="secondary" icon="refresh" onclick={() => void load()}>
				Muat ulang
			</Button>
			{#if !portal && yearHref}
				<Button size="sm" variant="secondary" icon="calendar" href={yearHref}>
					Kelola tahun ajaran
				</Button>
			{/if}
			{#if !portal && periodHref}
				<Button size="sm" variant="primary" icon="arrow-right" href={periodHref}>
					Kelola semester
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if foundationManaged}
		<Banner tone="warning" title="Dikelola Yayasan">
			Data dasar akademik (tahun ajaran, semester, mata pelajaran, tingkat, peminatan, dan kurikulum)
			dikelola dari ruang kerja Yayasan. Lembaga ini hanya dapat membaca ringkasan dan mengaturnya
			melalui data operasional masing-masing.
		</Banner>
	{/if}

	{#if loadError}
		<Banner tone="danger" onDismiss={() => (loadError = null)}>{loadError}</Banner>
	{/if}

	{#if loading}
		<p class="py-12 text-center text-sm text-slate-500" aria-live="polite">
			Memuat ringkasan pengaturan akademik…
		</p>
	{:else if sections.length === 0}
		<EmptyState
			icon="lock"
			title="Belum ada layar pengaturan yang dapat diakses"
			description="Peran atau ruang kerja ini belum memiliki akses baca ke data pengaturan akademik."
		/>
	{:else}
		<div class="grid gap-4 md:grid-cols-2">
			<section class="flex flex-col justify-between rounded-xl border border-slate-200 bg-white p-5">
				<div>
					<div class="flex items-start justify-between gap-2">
						<p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">
							Tahun ajaran aktif
						</p>
						{#if activeYear}
							<StatusBadge value="ACTIVE" label="Aktif" />
						{:else}
							<StatusBadge value="DRAFT" tone="warning" label="Belum aktif" />
						{/if}
					</div>
					<h2 class="mt-2 text-xl font-semibold text-slate-900">
						{activeYear ? String(activeYear.name ?? "Tanpa nama") : "Belum ada tahun ajaran aktif"}
					</h2>
					<p class="mt-1 text-sm text-slate-600">
						{activeYear
							? formatRange(activeYear)
							: "Tambahkan dan aktifkan tahun ajaran pada menu Tahun ajaran."}
					</p>
				</div>
				{#if !portal && yearHref}
					<div class="mt-4">
						<Button size="sm" variant="secondary" icon="arrow-right" href={yearHref}>
							Buka tahun ajaran
						</Button>
					</div>
				{/if}
			</section>

			<section class="flex flex-col justify-between rounded-xl border border-slate-200 bg-white p-5">
				<div>
					<div class="flex items-start justify-between gap-2">
						<p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">
							Semester aktif
						</p>
						{#if activePeriod}
							<StatusBadge value="ACTIVE" label="Aktif" />
						{:else}
							<StatusBadge value="DRAFT" tone="warning" label="Belum aktif" />
						{/if}
					</div>
					<h2 class="mt-2 text-xl font-semibold text-slate-900">
						{activePeriod ? String(activePeriod.name ?? "Tanpa nama") : "Belum ada semester aktif"}
					</h2>
					<p class="mt-1 text-sm text-slate-600">
						{activePeriod
							? formatRange(activePeriod)
							: "Tambahkan semester Ganjil/Genap pada menu Semester & periode lalu aktifkan."}
					</p>
				</div>
				{#if !portal && periodHref}
					<div class="mt-4">
						<Button size="sm" variant="secondary" icon="arrow-right" href={periodHref}>
							Buka semester &amp; periode
						</Button>
					</div>
				{/if}
			</section>
		</div>

		<section class="rounded-xl border border-slate-200 bg-white p-5">
			<div class="mb-4 flex flex-wrap items-center justify-between gap-2 border-b border-slate-100 pb-3">
				<div>
					<h2 class="text-base font-semibold text-slate-900">Kesiapan struktur akademik</h2>
					<p class="text-xs text-slate-500">
						{readyCount} dari {sections.length} komponen sudah berisi data. Penambahan dan perubahan dilakukan di halaman masing-masing.
					</p>
				</div>
			</div>

			<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
				{#each sections as section (section.key)}
					<div class="flex flex-col justify-between rounded-lg border border-slate-200 bg-slate-50/40 p-4">
						<div>
							<div class="flex items-start justify-between gap-2">
								<span class="inline-flex items-center gap-2 text-sm font-semibold text-slate-900">
									<Icon name={section.view.icon ?? "folder"} size={16} class="text-teal-700" />
									{section.label}
								</span>
								{#if section.error}
									<StatusBadge value="ERROR" tone="danger" label="Gagal" />
								{:else if (section.count ?? 0) > 0}
									<StatusBadge value="READY" tone="success" label="Siap" />
								{:else}
									<StatusBadge value="EMPTY" tone="neutral" label="Kosong" />
								{/if}
							</div>
							<p class="mt-3 text-2xl font-semibold text-slate-900 tabular-nums">
								{formatCount(section)}
							</p>
							{#if section.error}
								<p class="mt-1 text-xs text-rose-700">{section.error}</p>
							{:else if section.count === 0}
								<p class="mt-1 text-xs text-slate-500">Belum ada data tercatat.</p>
							{:else}
								<p class="mt-1 text-xs text-slate-500">Data tercatat pada ruang kerja ini.</p>
							{/if}
						</div>
						{#if !portal}
							<div class="mt-4">
								<a
									href={section.href}
									class="inline-flex min-h-9 items-center gap-1.5 text-xs font-semibold text-teal-800 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700"
								>
									Kelola {section.label.toLowerCase()}
									<Icon name="arrow-right" size={14} />
								</a>
							</div>
						{/if}
					</div>
				{/each}
			</div>
		</section>
	{/if}
</div>
