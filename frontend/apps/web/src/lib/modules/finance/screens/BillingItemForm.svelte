<script lang="ts">
// Create or edit one billing item: charge, recipients with a live preview, and schedule.
import { untrack } from "svelte";
import { session } from "#lib";
import { dateLongId, rupiah } from "../../../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import MoneyInput from "../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../shared/ui/index";
import {
	type Audience,
	type AudienceOptions,
	type BillingItem,
	type BillingItemDetail,
	type ClassRef,
	describeSchedule,
	emptyAudience,
	hasCriteria,
	itemProblem,
	type Preview,
	type Recipient,
	SCHEDULE_OPTIONS,
	type Schedule,
	type ScheduleKind,
	type StudentName,
	tomorrow,
	WEEKDAYS,
} from "./billingItems";

interface Props {
	options: AudienceOptions;
	/** Item being edited; empty when creating. */
	item: BillingItemDetail | null;
	/** A Foundation item can span institutions. */
	acrossInstitutions: boolean;
	onClose: () => void;
	onSaved: (item: BillingItem, created: boolean) => void;
}

const { options, item, acrossInstitutions, onClose, onSaved }: Props = $props();
const uid = $props.id();

type Mode = "all" | "criteria" | "names";
const initial = untrack(() => item);
const start = initial?.audience ?? emptyAudience();

let name = $state(initial?.name ?? "");
let amount = $state<number | null>(initial?.amount_minor ?? null);
let dueDays = $state(initial?.due_days ?? 14);
let mode = $state<Mode>(
	start.everyone || !initial
		? "all"
		: hasCriteria(start)
			? "criteria"
			: "names",
);
let institutionIds = $state<string[]>([...start.institution_ids]);
let gradeIds = $state<string[]>([...start.grade_level_ids]);
let classes = $state<ClassRef[]>(start.classes.map((c) => ({ ...c })));
let years = $state<number[]>([...start.entry_years]);
let genders = $state<string[]>([...start.genders]);
const nameOf = (id: string) =>
	initial?.students.find((s) => s.student_id === id)?.full_name ??
	"Siswa tidak ditemukan";
const named = (ids: string[]): StudentName[] =>
	ids.map((id) => ({ student_id: id, full_name: nameOf(id) }));
let added = $state<StudentName[]>(named(start.student_ids));
let excluded = $state<StudentName[]>(named(start.excluded_student_ids));

let kind = $state<ScheduleKind>(initial?.schedule.kind ?? "MANUAL");
let startsOn = $state(initial?.schedule.starts_on ?? tomorrow());
let endsOn = $state(initial?.schedule.ends_on ?? "");
let weekdays = $state<number[]>([...(initial?.schedule.weekdays ?? [])]);
let runDates = $state<string[]>([...(initial?.schedule.run_dates ?? [])]);
let newDate = $state("");

const audience = $derived.by((): Audience => {
	const criteria = mode === "criteria";
	return {
		everyone: mode === "all",
		institution_ids: criteria ? institutionIds : [],
		grade_level_ids: criteria ? gradeIds : [],
		classes: criteria ? classes : [],
		entry_years: criteria ? years : [],
		genders: criteria ? genders : [],
		student_ids: mode === "all" ? [] : added.map((s) => s.student_id),
		excluded_student_ids:
			mode === "names" ? [] : excluded.map((s) => s.student_id),
	};
});
const schedule = $derived.by(
	(): Schedule => ({
		kind,
		starts_on: kind === "MANUAL" || kind === "DATES" ? null : startsOn || null,
		ends_on: kind === "MANUAL" || kind === "DATES" ? null : endsOn || null,
		weekdays: kind === "DAILY" ? [...weekdays].sort() : [],
		run_dates: kind === "DATES" ? runDates : [],
	}),
);
const problem = $derived(itemProblem(name, amount, audience, schedule));
const institutionName = (id: string | null) =>
	options.institutions.find((i) => i.id === id)?.name ?? "";
const inChosen = (id: string | null) =>
	id === null || institutionIds.length === 0 || institutionIds.includes(id);
const classOptions = $derived(
	options.classes.filter((c) => inChosen(c.institution_id)),
);
const gradeOptions = $derived(
	options.grade_levels.filter((g) => inChosen(g.institution_id)),
);

function toggle<T>(list: T[], value: T): T[] {
	return list.includes(value)
		? list.filter((v) => v !== value)
		: [...list, value];
}

function toggleInstitution(id: string) {
	institutionIds = toggle(institutionIds, id);
	// Classes and grades of institutions that are no longer listed would silently match nobody.
	classes = classes.filter((c) => inChosen(c.institution_id));
	gradeIds = gradeIds.filter((g) =>
		inChosen(
			options.grade_levels.find((o) => o.id === g)?.institution_id ?? null,
		),
	);
}

const sameClass = (a: ClassRef, b: ClassRef) =>
	a.institution_id === b.institution_id && a.name === b.name;

function toggleClass(value: ClassRef) {
	classes = classes.some((c) => sameClass(c, value))
		? classes.filter((c) => !sameClass(c, value))
		: [...classes, value];
}

// ---- Preview: follows the audience with a short pause between changes.
let preview = $state<Preview | null>(null);
let previewError = $state<string | null>(null);
let previewing = $state(false);
let previewSeq = 0;

$effect(() => {
	const body = JSON.stringify({ audience });
	const ready =
		audience.everyone ||
		hasCriteria(audience) ||
		audience.student_ids.length > 0;
	const seq = ++previewSeq;
	if (!ready) {
		preview = null;
		previewError = null;
		previewing = false;
		return;
	}
	previewing = true;
	const timer = setTimeout(async () => {
		try {
			const res = await session.client.apiWrite<Preview>(
				"/invoicing/billing-items/preview",
				{ method: "POST", body },
			);
			if (seq !== previewSeq) return;
			preview = res.data;
			previewError = null;
		} catch (e) {
			if (seq !== previewSeq) return;
			preview = null;
			previewError =
				e instanceof Error ? e.message : "Daftar penerima gagal dimuat.";
		} finally {
			if (seq === previewSeq) previewing = false;
		}
	}, 350);
	return () => clearTimeout(timer);
});

// ---- Picking students by name.
let term = $state("");
let found = $state<Recipient[]>([]);
let searching = $state(false);
let searchError = $state<string | null>(null);
let searchSeq = 0;

$effect(() => {
	const q = term.trim();
	const seq = ++searchSeq;
	searchError = null;
	if (q.length < 2) {
		found = [];
		searching = false;
		return;
	}
	searching = true;
	const timer = setTimeout(async () => {
		try {
			const res = await session.client.apiList<{ data?: Recipient[] }>(
				"/invoicing/billing-students",
				`q=${encodeURIComponent(q)}`,
			);
			if (seq === searchSeq) found = res.data ?? [];
		} catch (e) {
			if (seq !== searchSeq) return;
			found = [];
			searchError = e instanceof Error ? e.message : "Pencarian gagal.";
		} finally {
			if (seq === searchSeq) searching = false;
		}
	}, 300);
	return () => clearTimeout(timer);
});

function addStudent(s: StudentName) {
	excluded = excluded.filter((e) => e.student_id !== s.student_id);
	if (!added.some((a) => a.student_id === s.student_id)) {
		added = [...added, { student_id: s.student_id, full_name: s.full_name }];
	}
	term = "";
}

function leaveOut(s: StudentName) {
	const wasAdded =
		mode !== "all" && added.some((a) => a.student_id === s.student_id);
	added = added.filter((a) => a.student_id !== s.student_id);
	if (mode !== "names" && !wasAdded) {
		excluded = [
			...excluded,
			{ student_id: s.student_id, full_name: s.full_name },
		];
	}
}

function addDate() {
	if (newDate && !runDates.includes(newDate)) {
		runDates = [...runDates, newDate].sort();
	}
	newDate = "";
}

let saving = $state(false);
let error = $state<string | null>(null);

async function save() {
	if (problem || saving) return;
	saving = true;
	error = null;
	try {
		const res = await session.client.apiWrite<BillingItem>(
			item ? `/invoicing/billing-items/${item.id}` : "/invoicing/billing-items",
			{
				method: item ? "PUT" : "POST",
				body: JSON.stringify({
					name: name.trim(),
					amount_minor: amount,
					audience,
					schedule,
					due_days: dueDays,
				}),
			},
		);
		onSaved(res.data, !item);
	} catch (e) {
		error = e instanceof Error ? e.message : "Item tagihan gagal disimpan.";
	} finally {
		saving = false;
	}
}

const chip =
	"inline-flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm";
const chipTone = (on: boolean) =>
	on
		? "border-teal-700 bg-teal-50 font-medium text-teal-950"
		: "border-slate-300 bg-white text-slate-800 hover:bg-slate-50";
</script>

{#snippet choice(label: string, on: boolean, change: () => void)}
	<label class="{chip} {chipTone(on)}">
		<input type="checkbox" class="size-4 accent-teal-700" checked={on} onchange={change} />
		{label}
	</label>
{/snippet}

{#snippet names(list: StudentName[], remove: (s: StudentName) => void)}
	<ul class="mt-2 flex flex-wrap gap-2">
		{#each list as s (s.student_id)}
			<li class="inline-flex min-h-11 items-center gap-1 rounded-md border border-slate-300 bg-slate-50 pl-3 text-sm text-slate-800">
				{s.full_name}
				<button type="button" class="min-h-11 cursor-pointer rounded-md px-3 text-slate-600 hover:bg-slate-200" aria-label="Hapus {s.full_name} dari pilihan" onclick={() => remove(s)}>Hapus</button>
			</li>
		{/each}
	</ul>
{/snippet}

<Dialog
	open
	size="xl"
	title={item ? `Ubah ${item.name}` : "Buat item tagihan"}
	description={item ? "Perubahan berlaku untuk tagihan berikutnya. Tagihan yang sudah terbit tidak berubah." : undefined}
	{onClose}
>
	<form
		id="{uid}-form"
		class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,20rem)]"
		onsubmit={(e) => {
			e.preventDefault();
			void save();
		}}
	>
		<div class="min-w-0 space-y-6">
			<section class="grid gap-3 sm:grid-cols-2">
				<label class="{fieldLabelClass} sm:col-span-2">
					<span class={fieldLabelTextClass}>Nama item</span>
					<input class={controlClass} maxlength="120" placeholder="SPP" bind:value={name} />
				</label>
				<div class="text-sm">
					<label class={fieldLabelTextClass} for="{uid}-amount">Nominal per siswa</label>
					<MoneyInput id="{uid}-amount" value={amount} onChange={(v) => (amount = v)} />
				</div>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Jatuh tempo (hari setelah terbit)</span>
					<input class={controlClass} type="number" min="0" max="365" required bind:value={dueDays} />
				</label>
			</section>

			<section class="space-y-3">
				<h3 class="text-sm font-semibold text-slate-900">Siapa yang ditagih</h3>
				<div class="flex flex-wrap gap-2" role="radiogroup" aria-label="Siapa yang ditagih">
					{#each [["all", "Semua siswa aktif"], ["criteria", "Menurut kriteria"], ["names", "Nama tertentu saja"]] as [value, label] (value)}
						<label class="{chip} {chipTone(mode === value)}">
							<input type="radio" class="size-4 accent-teal-700" name="{uid}-mode" {value} checked={mode === value} onchange={() => (mode = value as Mode)} />
							{label}
						</label>
					{/each}
				</div>

				{#if mode === "criteria"}
					<p class="text-sm text-slate-600">
						Siswa harus cocok dengan semua baris yang diisi. Dalam satu baris, cukup cocok dengan salah satu pilihan.
					</p>
					{#if acrossInstitutions}
						<fieldset>
							<legend class="{fieldLabelTextClass} text-sm">Lembaga</legend>
							<div class="flex flex-wrap gap-2">
								{#each options.institutions as i (i.id)}
									{@render choice(i.name, institutionIds.includes(i.id), () => toggleInstitution(i.id))}
								{:else}
									<p class="text-sm text-slate-600">Belum ada lembaga di Yayasan ini.</p>
								{/each}
							</div>
						</fieldset>
					{/if}
					<fieldset>
						<legend class="{fieldLabelTextClass} text-sm">Tingkat atau kelas</legend>
						<div class="flex max-h-56 flex-wrap gap-2 overflow-y-auto">
							{#each gradeOptions as g (g.id)}
								{@render choice(
									`Semua tingkat ${g.name}${acrossInstitutions && g.institution_id ? ` (${institutionName(g.institution_id)})` : ""}`,
									gradeIds.includes(g.id),
									() => (gradeIds = toggle(gradeIds, g.id)),
								)}
							{/each}
							{#each classOptions as c (`${c.institution_id}:${c.name}`)}
								{@render choice(
									acrossInstitutions ? `${c.name} (${institutionName(c.institution_id)})` : c.name,
									classes.some((k) => sameClass(k, c)),
									() => toggleClass(c),
								)}
							{/each}
							{#if gradeOptions.length + classOptions.length === 0}
								<p class="text-sm text-slate-600">Belum ada siswa aktif yang masuk kelas.</p>
							{/if}
						</div>
					</fieldset>
					<fieldset>
						<legend class="{fieldLabelTextClass} text-sm">Tahun masuk</legend>
						<div class="flex flex-wrap gap-2">
							{#each options.entry_years as y (y)}
								{@render choice(String(y), years.includes(y), () => (years = toggle(years, y)))}
							{:else}
								<p class="text-sm text-slate-600">Tahun masuk belum diisi di data siswa.</p>
							{/each}
						</div>
					</fieldset>
					<fieldset>
						<legend class="{fieldLabelTextClass} text-sm">Jenis kelamin</legend>
						<div class="flex flex-wrap gap-2">
							{@render choice("Laki-laki", genders.includes("L"), () => (genders = toggle(genders, "L")))}
							{@render choice("Perempuan", genders.includes("P"), () => (genders = toggle(genders, "P")))}
						</div>
					</fieldset>
				{/if}

				{#if mode !== "all"}
				<div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>{mode === "names" ? "Cari siswa" : "Tambah siswa di luar pilihan di atas"}</span>
						<input class={controlClass} type="search" autocomplete="off" placeholder="Nama atau NIS, minimal 2 huruf" bind:value={term} />
					</label>
					{#if searching}
						<p class="mt-1 text-sm text-slate-600" role="status">Mencari siswa…</p>
					{:else if searchError}
						<p class="mt-1 text-sm text-rose-700" role="alert">{searchError}</p>
					{:else if term.trim().length >= 2}
						<ul class="mt-1 max-h-56 divide-y divide-slate-100 overflow-y-auto rounded-md border border-slate-200">
							{#each found as s (s.student_id)}
								<li>
									<button type="button" class="min-h-11 w-full cursor-pointer px-3 py-2 text-left text-sm hover:bg-slate-50" onclick={() => addStudent(s)}>
										<span class="font-medium text-slate-900">{s.full_name}</span>
										<span class="text-slate-600">{[s.nis, s.class_name, acrossInstitutions ? s.institution_name : null].filter(Boolean).join(" · ")}</span>
									</button>
								</li>
							{:else}
								<li class="px-3 py-2 text-sm text-slate-600">Tidak ada siswa aktif dengan nama atau NIS itu.</li>
							{/each}
						</ul>
					{/if}
					{#if added.length > 0}
						{@render names(added, (s) => (added = added.filter((a) => a.student_id !== s.student_id)))}
					{/if}
				</div>
				{/if}
				{#if mode !== "names" && excluded.length > 0}
					<div>
						<p class="text-sm font-medium text-slate-800">Tidak ditagih</p>
						{@render names(excluded, (s) => (excluded = excluded.filter((e) => e.student_id !== s.student_id)))}
					</div>
				{/if}
			</section>

			<section class="space-y-3">
				<label class={fieldLabelClass}>
					<span class="mb-1 block text-sm font-semibold text-slate-900">Kapan terbit</span>
					<select class={controlClass} bind:value={kind}>
						{#each SCHEDULE_OPTIONS as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
					</select>
				</label>
				{#if kind === "DATES"}
					<div class="flex items-end gap-2">
						<label class="{fieldLabelClass} flex-1">
							<span class={fieldLabelTextClass}>Tanggal terbit</span>
							<input class={controlClass} type="date" bind:value={newDate} />
						</label>
						<Button onclick={addDate} disabled={!newDate}>Tambah tanggal</Button>
					</div>
					<ul class="flex flex-wrap gap-2">
						{#each runDates as d (d)}
							<li class="inline-flex min-h-11 items-center rounded-md border border-slate-300 bg-slate-50 pl-3 text-sm text-slate-800">
								{dateLongId(d)}
								<button type="button" class="min-h-11 cursor-pointer rounded-md px-3 text-slate-600 hover:bg-slate-200" aria-label="Hapus tanggal {dateLongId(d)}" onclick={() => (runDates = runDates.filter((r) => r !== d))}>Hapus</button>
							</li>
						{/each}
					</ul>
				{:else if kind !== "MANUAL"}
					<div class="grid gap-3 sm:grid-cols-2">
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Terbit pertama</span>
							<input class={controlClass} type="date" bind:value={startsOn} />
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Berakhir (boleh kosong)</span>
							<input class={controlClass} type="date" min={startsOn} bind:value={endsOn} />
						</label>
					</div>
					{#if kind === "DAILY"}
						<fieldset>
							<legend class="{fieldLabelTextClass} text-sm">Hanya pada hari (kosong berarti tiap hari)</legend>
							<div class="flex flex-wrap gap-2">
								{#each WEEKDAYS as day, i (day)}
									{@render choice(day, weekdays.includes(i + 1), () => (weekdays = toggle(weekdays, i + 1)))}
								{/each}
							</div>
						</fieldset>
					{/if}
				{/if}
				{#if kind !== "MANUAL"}
					<p class="text-sm text-slate-600">
						{describeSchedule(schedule)}. Tagihan dibuat pada tanggal itu, paling lambat satu jam setelah pergantian hari (WIB). Siswa baru yang cocok ikut ditagih.
					</p>
				{/if}
			</section>
		</div>

		<aside class="min-w-0 self-start rounded-lg border border-slate-200 bg-slate-50 p-4 lg:sticky lg:top-0" aria-live="polite">
			<h3 class="text-sm font-semibold text-slate-900">Penerima saat ini</h3>
			{#if previewError}
				<p class="mt-2 text-sm text-rose-700">{previewError}</p>
			{:else if preview}
				<p class="mt-2 text-2xl font-semibold tabular-nums text-slate-900 {previewing ? 'opacity-50' : ''}">{preview.count} siswa</p>
				{#if amount}
					<p class="text-sm text-slate-700">Total {rupiah(amount * preview.count)} sekali terbit</p>
				{/if}
				{#if preview.skipped_institutions.length > 0}
					<div class="mt-3">
						<Banner tone="warning">Tidak ditagih karena modul Tagihan belum aktif: {preview.skipped_institutions.join(", ")}.</Banner>
					</div>
				{/if}
				{#if acrossInstitutions && preview.institutions.length > 0}
					<ul class="mt-3 space-y-1 text-sm text-slate-700">
						{#each preview.institutions as i (i.id)}
							<li class="flex justify-between gap-2"><span class="min-w-0 truncate">{i.name}</span><span class="tabular-nums">{i.count}</span></li>
						{/each}
					</ul>
				{/if}
				{#if preview.count === 0}
					<p class="mt-2 text-sm text-slate-600">Tidak ada siswa aktif yang cocok. Periksa pilihannya.</p>
				{:else}
					<ul class="mt-3 max-h-80 divide-y divide-slate-200 overflow-y-auto border-t border-slate-200 text-sm">
						{#each preview.recipients as r (r.student_id)}
							<li class="flex items-center justify-between gap-2">
								<span class="min-w-0 py-1">
									<span class="block truncate text-slate-900">{r.full_name}</span>
									{#if r.class_name}<span class="block truncate text-xs text-slate-600">{r.class_name}</span>{/if}
								</span>
								<button type="button" class="min-h-11 shrink-0 cursor-pointer rounded-md px-2 text-slate-600 hover:bg-slate-200" aria-label="Jangan tagih {r.full_name}" onclick={() => leaveOut(r)}>Keluarkan</button>
							</li>
						{/each}
					</ul>
					{#if preview.count > preview.recipients.length}
						<p class="mt-2 text-xs text-slate-600">Menampilkan {preview.recipients.length} nama pertama. Semua {preview.count} siswa tetap ditagih.</p>
					{/if}
				{/if}
			{:else if previewing}
				<p class="mt-2 text-sm text-slate-600">Menghitung penerima…</p>
			{:else}
				<p class="mt-2 text-sm text-slate-600">Pilih siapa yang ditagih untuk melihat daftarnya.</p>
			{/if}
		</aside>
	</form>

	{#snippet footer()}
		<div class="mr-auto self-center text-sm">
			{#if error}<p class="text-rose-700" role="alert">{error}</p>
			{:else if problem}<p class="text-slate-600">{problem}</p>{/if}
		</div>
		<Button onclick={onClose}>Batal</Button>
		<Button variant="primary" loading={saving} disabled={!!problem} onclick={() => void save()}>Simpan item</Button>
	{/snippet}
</Dialog>
