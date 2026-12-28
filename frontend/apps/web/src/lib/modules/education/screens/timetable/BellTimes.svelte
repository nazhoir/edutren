<script lang="ts">
// Bell times: a start time and a list of durations. Changing one row moves the rest.
import { session } from "#lib";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../../shared/ui/form/control";
import { Banner, Button, Icon } from "../../../../shared/ui/index";
import {
	type Block,
	type Board,
	clock,
	clockRange,
	DAY_GROUPS,
	DAY_NAMES,
	type DayPlan,
	DEFAULT_DAYS,
	defaultPlan,
	KIND_LABEL,
	lessonCount,
	lessonMinutes,
	planFromSlots,
	planProblem,
	type SlotKind,
	slotsFromPlan,
	withLessonCount,
	withLessonMinutes,
} from "./timetable";

const {
	board,
	canWrite,
	onDirty,
	onSaved,
}: {
	board: Board;
	canWrite: boolean;
	onDirty: (dirty: boolean) => void;
	onSaved: (message: string) => Promise<void>;
} = $props();

function readPlans(): Record<string, DayPlan> {
	const plans: Record<string, DayPlan> = {};
	for (const group of [DEFAULT_DAYS, ...DAY_GROUPS]) {
		const slots = board.slots.filter((s) => s.day_group === group);
		if (slots.length) plans[group] = planFromSlots(slots);
	}
	plans[DEFAULT_DAYS] ??= defaultPlan();
	return plans;
}

let plans = $state(readPlans());
let days = $state([...board.school_days]);
let current = $state(DEFAULT_DAYS);
let saving = $state(false);
let error = $state<string | null>(null);

const isNew = $derived(board.slots.length === 0);
const plan = $derived(plans[current] as DayPlan);
const slots = $derived(slotsFromPlan(plan, current));
const own = $derived(DAY_GROUPS.filter((group) => plans[group]));
const free = $derived(
	DAY_GROUPS.filter((group, i) => !plans[group] && days.includes(i + 1)),
);
const nameOf = (group: string) =>
	group === DEFAULT_DAYS
		? "hari biasa"
		: (DAY_NAMES[DAY_GROUPS.indexOf(group)] as string);

function touch() {
	error = null;
	onDirty(true);
}
function setPlan(next: DayPlan) {
	plans = { ...plans, [current]: next };
	touch();
}
function setBlock(index: number, change: Partial<Block>) {
	setPlan({
		...plan,
		blocks: plan.blocks.map((b, i) => (i === index ? { ...b, ...change } : b)),
	});
}
function insertAfter(index: number) {
	const blocks = [...plan.blocks];
	blocks.splice(index + 1, 0, {
		kind: "ISTIRAHAT",
		label: "Istirahat",
		minutes: 15,
	});
	setPlan({ ...plan, blocks });
}
function removeBlock(index: number) {
	setPlan({ ...plan, blocks: plan.blocks.filter((_, i) => i !== index) });
}
function toggleDay(day: number) {
	days = days.includes(day)
		? days.filter((d) => d !== day)
		: [...days, day].sort((a, b) => a - b);
	touch();
}
function addDay(group: string) {
	if (!group) return;
	plans = {
		...plans,
		[group]: structuredClone($state.snapshot(plans[DEFAULT_DAYS]) as DayPlan),
	};
	current = group;
	touch();
}
function dropDay() {
	const { [current]: _, ...rest } = plans;
	current = DEFAULT_DAYS;
	plans = rest;
	touch();
}
const toMinute = (value: string) => {
	const [h, m] = value.split(":").map(Number);
	return (h ?? 0) * 60 + (m ?? 0);
};
const toInput = (minute: number) =>
	`${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;

async function save(event: SubmitEvent) {
	event.preventDefault();
	const problem = days.length
		? Object.entries(plans)
				.map(([group, p]) => planProblem(p, nameOf(group)))
				.find(Boolean)
		: "Pilih minimal satu hari sekolah.";
	if (problem) {
		error = problem;
		return;
	}
	saving = true;
	error = null;
	try {
		const res = await session.client.apiWrite<{ moved: number }>(
			"/academic/timetable/hours",
			{
				method: "PUT",
				body: JSON.stringify({
					school_days: days,
					slots: Object.entries(plans).flatMap(([group, p]) =>
						slotsFromPlan(p, group),
					),
				}),
			},
		);
		await onSaved(
			res.data.moved > 0
				? `Jam pelajaran tersimpan. ${res.data.moved} jadwal ikut berpindah ke jam yang baru.`
				: "Jam pelajaran tersimpan.",
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Jam pelajaran gagal disimpan.";
	} finally {
		saving = false;
	}
}
</script>

<form class="space-y-5" onsubmit={save} novalidate>
		<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5">
			<h2 class="text-sm font-semibold text-slate-900">Hari sekolah</h2>
			<fieldset disabled={!canWrite} class="mt-3 flex flex-wrap gap-2">
				<legend class="sr-only">Hari sekolah</legend>
				{#each DAY_NAMES as name, i (name)}
					{@const on = days.includes(i + 1)}
					<button
						type="button"
						aria-pressed={on}
						class="min-h-11 cursor-pointer rounded-md border px-4 text-sm font-medium disabled:cursor-default {on
							? 'border-teal-700 bg-teal-50 text-teal-900'
							: 'border-slate-300 bg-white text-slate-500 hover:bg-slate-50'}"
						onclick={() => toggleDay(i + 1)}
					>
						{name}
					</button>
				{/each}
			</fieldset>
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4 sm:p-5">
			<div class="flex flex-wrap items-center gap-2">
				<h2 class="mr-2 text-sm font-semibold text-slate-900">Susunan jam</h2>
				{#each [DEFAULT_DAYS, ...own] as group (group)}
					<button
						type="button"
						aria-pressed={current === group}
						class="min-h-11 cursor-pointer rounded-md px-3 text-sm font-medium {current === group
							? 'bg-slate-900 text-slate-50'
							: 'bg-slate-100 text-slate-700 hover:bg-slate-200'}"
						onclick={() => (current = group)}
					>
						{group === DEFAULT_DAYS ? "Hari biasa" : nameOf(group)}
					</button>
				{/each}
				{#if canWrite && free.length}
					<select
						class="{controlClass} sm:w-auto"
						aria-label="Tambah hari dengan jam berbeda"
						value=""
						onchange={(e) => {
							addDay(e.currentTarget.value);
							e.currentTarget.value = "";
						}}
					>
						<option value="">Ada hari yang jamnya beda?</option>
						{#each free as group (group)}<option value={group}>{nameOf(group)}</option>{/each}
					</select>
				{/if}
				{#if canWrite && current !== DEFAULT_DAYS}
					<Button variant="ghost" onclick={dropDay}>Samakan {nameOf(current)} dengan hari biasa</Button>
				{/if}
			</div>

			<fieldset disabled={!canWrite}>
			<legend class="sr-only">Susunan jam {nameOf(current)}</legend>
			<div class="mt-4 grid gap-4 sm:grid-cols-3">
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Masuk pukul</span>
					<input
						type="time"
						class={controlClass}
						value={toInput(plan.start)}
						onchange={(e) => e.currentTarget.value && setPlan({ ...plan, start: toMinute(e.currentTarget.value) })}
					/>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Lama satu jam pelajaran (menit)</span>
					<input
						type="number"
						min="5"
						max="240"
						class={controlClass}
						value={lessonMinutes(plan)}
						onchange={(e) => setPlan(withLessonMinutes(plan, Math.min(240, Math.max(5, Math.round(+e.currentTarget.value) || 45))))}
					/>
				</label>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Jumlah jam pelajaran</span>
					<input
						type="number"
						min={current === DEFAULT_DAYS ? 1 : 0}
						max="20"
						class={controlClass}
						value={lessonCount(plan)}
						onchange={(e) => setPlan(withLessonCount(plan, Math.min(20, Math.max(current === DEFAULT_DAYS ? 1 : 0, Math.round(+e.currentTarget.value) || 0))))}
					/>
				</label>
			</div>

			<ol class="mt-4 divide-y divide-slate-100 rounded-md border border-slate-200">
				{#each plan.blocks as block, i (i)}
					{@const slot = slots[i]}
					<li class="flex flex-wrap items-center gap-x-3 gap-y-2 px-3 py-2 {block.kind === 'PELAJARAN' ? '' : 'bg-slate-50'}">
						<div class="flex min-w-0 flex-1 flex-col gap-x-3 gap-y-1 {block.kind === 'PELAJARAN' ? '' : 'basis-60'} sm:flex-row sm:items-center">
							<span class="w-28 shrink-0 text-sm text-slate-600 tabular-nums">
								{slot ? clockRange(slot.starts_minute, slot.ends_minute) : ""}
							</span>
							{#if block.kind === "PELAJARAN"}
								<span class="min-w-0 flex-1 text-sm font-medium text-slate-900">{slot?.label}</span>
							{:else}
								<span class="flex min-w-0 flex-1 gap-2">
									<input
										class="{controlClass} min-w-0 flex-1"
										aria-label="Nama kegiatan"
										maxlength="60"
										value={block.label}
										placeholder={KIND_LABEL[block.kind]}
										oninput={(e) => setBlock(i, { label: e.currentTarget.value })}
									/>
									<select
										class="{controlClass} !w-32"
										aria-label="Jenis kegiatan"
										value={block.kind}
										onchange={(e) => {
											const kind = e.currentTarget.value as SlotKind;
											const renamed = block.label === "" || Object.values(KIND_LABEL).includes(block.label);
											setBlock(i, { kind, ...(renamed ? { label: KIND_LABEL[kind] } : {}) });
										}}
									>
										{#each Object.entries(KIND_LABEL).filter(([key]) => key !== "PELAJARAN") as [key, label] (key)}
											<option value={key}>{label}</option>
										{/each}
									</select>
								</span>
							{/if}
						</div>
						<label class="flex items-center gap-2 text-sm text-slate-600">
							<input
								type="number"
								min="5"
								max="240"
								class="{controlClass} !w-20"
								aria-label="Lama {slot?.label ?? 'baris'} dalam menit"
								value={block.minutes}
								onchange={(e) => setBlock(i, { minutes: Math.round(+e.currentTarget.value) || 0 })}
							/>
							<span class="hidden sm:inline">menit</span>
						</label>
						{#if canWrite}
							<span class="flex gap-1">
								<Button size="sm" variant="ghost" icon="plus" label="Tambah istirahat setelah {slot?.label}" onclick={() => insertAfter(i)}><span class="hidden sm:inline">Istirahat</span></Button>
								<Button size="sm" variant="ghost" icon="trash" label="Hapus {slot?.label}" onclick={() => removeBlock(i)}></Button>
							</span>
						{/if}
					</li>
				{:else}
					<li class="px-3 py-6 text-center text-sm text-slate-600">Tidak ada pelajaran pada hari ini.</li>
				{/each}
			</ol>
			</fieldset>
			<p class="mt-2 text-sm text-slate-600">
				Selesai pukul <strong class="font-semibold text-slate-900 tabular-nums">{clock(slots.at(-1)?.ends_minute ?? plan.start)}</strong>.
				{#if !isNew}Jadwal yang sudah disusun ikut berpindah sesuai nomor jamnya.{/if}
			</p>
		</section>

	{#if error}<Banner tone="danger">{error}</Banner>{/if}
	{#if canWrite}
		<div class="flex justify-end">
			<Button type="submit" variant="primary" icon="save" loading={saving}>Simpan jam pelajaran</Button>
		</div>
	{:else}
		<p class="flex items-center gap-2 text-sm text-slate-600"><Icon name="lock" size={16} />Peran Anda hanya dapat melihat jam pelajaran.</p>
	{/if}
</form>
