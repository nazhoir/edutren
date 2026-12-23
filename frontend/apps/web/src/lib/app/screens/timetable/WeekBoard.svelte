<script lang="ts">
// The weekly board. Click a subject then an hour, click an empty hour then a subject,
// or drag. Hours that would clash say why before anything is saved.
import { tick } from "svelte";
import { session } from "#lib";
import { controlClass } from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	Icon,
} from "../../../shared/ui/index";
import ClassPicker from "./ClassPicker.svelte";
import EntryDialog from "./EntryDialog.svelte";
import PrintSheet from "./PrintSheet.svelte";
import {
	type Assignment,
	type Board,
	blockedReason,
	clockRange,
	dayName,
	type Entry,
	entriesIn,
	gridRows,
	hoursLeft,
	type Lesson,
	lessonOf,
	lessonOfEntry,
	outsideGrid,
	placedHours,
	roomTaken,
	roomTakenText,
	type Slot,
	swapBlocked,
	UNPLACED_REASON,
	type Weeks,
	weeksLabel,
	weeksOf,
} from "./timetable";

let {
	board = $bindable(),
	groupId = $bindable(),
	canWrite,
	periodName,
	reload,
	openTab,
}: {
	board: Board;
	groupId: string;
	canWrite: boolean;
	periodName: string;
	reload: (periodId?: string) => Promise<void>;
	openTab: (key: string) => void;
} = $props();

type Pick =
	{ kind: "new"; assignment: Assignment } | { kind: "move"; entry: Entry };
type Unplaced = { assignment_id: string; hours: number; reason: string };

let view = $state<"class" | "teacher">("class");
let teacherId = $state("");
let pick = $state<Pick | null>(null);
let dragging = $state(false);
let choose = $state<{ day: number; slot: Slot; weeks: Weeks } | null>(null);
let openId = $state<string | null>(null);
let mobileDay = $state(0);
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let undo = $state<string[]>([]);
let unplaced = $state<Unplaced[]>([]);
let auto = $state<"class" | "all" | null>(null);
let copyOpen = $state(false);
let copyFrom = $state("");
let printOpen = $state(false);
let printing = $state<
	{ title: string; entries: Entry[]; by: "class" | "teacher" }[]
>([]);

const days = $derived(board.school_days);
const shownDay = $derived(
	days.includes(mobileDay) ? mobileDay : (days[0] ?? 1),
);
const rows = $derived(gridRows(board, days));
const hasHours = $derived(rows.some((r) => r.kind === "lesson"));
const group = $derived(board.groups.find((g) => g.id === groupId));
const assignments = $derived(
	board.assignments.filter((a) => a.group_id === groupId),
);
const teaching = $derived(
	board.teachers.filter(
		(t) =>
			board.assignments.some((a) => a.employee_id === t.id) ||
			board.entries.some((e) => e.employee_id === t.id),
	),
);
const shownTeacher = $derived(
	teaching.find((t) => t.id === teacherId) ?? teaching[0],
);
const entries = $derived(
	view === "class"
		? board.entries.filter((e) => e.group_id === groupId)
		: board.entries.filter((e) => e.employee_id === shownTeacher?.id),
);
const outside = $derived(outsideGrid(board, days, entries));
const waiting = $derived(
	assignments
		.map((a) => ({ a, left: hoursLeft(board.entries, a) }))
		.filter((w) => w.left > 0),
);
const target = $derived(
	assignments.reduce((sum, a) => sum + a.weekly_hours, 0),
);
const left = $derived(waiting.reduce((sum, w) => sum + w.left, 0));
const leftOf = $derived.by(() => {
	const map = new Map<string, number>();
	for (const a of board.assignments)
		map.set(
			a.group_id,
			(map.get(a.group_id) ?? 0) + hoursLeft(board.entries, a),
		);
	return map;
});
const allLeft = $derived([...leftOf.values()].reduce((sum, n) => sum + n, 0));
const opened = $derived(board.entries.find((e) => e.id === openId) ?? null);
const lesson = $derived<Lesson | null>(
	pick?.kind === "new"
		? lessonOf(pick.assignment)
		: pick?.kind === "move"
			? lessonOfEntry(board, pick.entry)
			: null,
);
const movingId = $derived(pick?.kind === "move" ? pick.entry.id : null);
const pickName = $derived(
	pick?.kind === "new" ? pick.assignment.subject : (pick?.entry.subject ?? ""),
);

const say = (e: unknown, fallback: string) =>
	e instanceof Error ? e.message : fallback;
function clearMessages() {
	error = null;
	notice = null;
	undo = [];
	unplaced = [];
}
function merge(changed: Entry[]) {
	const ids = new Set(changed.map((e) => e.id));
	board.entries = [...board.entries.filter((e) => !ids.has(e.id)), ...changed];
}
function selectGroup(id: string) {
	groupId = id;
	pick = null;
	clearMessages();
}

/** Runs one write; on a clash the board is read again because someone else changed it. */
async function run(
	work: () => Promise<void>,
	fallback: string,
): Promise<boolean> {
	if (busy) return false;
	busy = true;
	clearMessages();
	try {
		await work();
		return true;
	} catch (e) {
		const text = say(e, fallback);
		await reload();
		error = text;
		return false;
	} finally {
		busy = false;
	}
}

const write = <T>(path: string, method: string, body?: unknown) =>
	session.client.apiWrite<T>(`/academic/timetable/${path}`, {
		method,
		...(body === undefined ? {} : { body: JSON.stringify(body) }),
	});

async function add(
	a: Assignment,
	day: number,
	slot: Slot,
	weeks: Weeks = "ALL",
) {
	const done = await run(async () => {
		const res = await write<Entry[]>("entries", "POST", {
			assignment_id: a.id,
			day_of_week: day,
			starts_minute: slot.starts_minute,
			ends_minute: slot.ends_minute,
			weeks,
		});
		merge(res.data);
	}, "Pelajaran gagal ditaruh.");
	// Keep the subject in hand while it still has hours to place.
	if (!done || hoursLeft(board.entries, a) === 0) pick = null;
}

async function move(entry: Entry, day: number, slot: Slot, swap?: Entry) {
	pick = null;
	if (entry.day_of_week === day && entry.starts_minute === slot.starts_minute)
		return;
	const ids = swap ? [entry.id, swap.id] : [entry.id];
	const crowded = [
		{
			of: entry,
			day,
			hour: {
				starts_minute: slot.starts_minute,
				ends_minute: slot.ends_minute,
			},
		},
		...(swap ? [{ of: swap, day: entry.day_of_week, hour: entry }] : []),
	].flatMap(({ of, day: to, hour }) => {
		const user = roomTaken(
			board,
			{ room: of.room, weeks: weeksOf(of), day: to },
			hour,
			ids,
		);
		return user && of.room ? [roomTakenText(of.room, user)] : [];
	});
	if (
		crowded.length &&
		!(await confirmDialog({
			title: "Pakai ruang bersama?",
			message: `${crowded.join(" ")} Lanjutkan bila kedua kelas memang belajar di ruang yang sama. Bila tidak, ganti dulu ruang pelajaran ini.`,
			confirmLabel: "Pakai bersama",
			tone: "primary",
		}))
	)
		return;
	await run(async () => {
		const res = await write<Entry[]>(`entries/${entry.id}`, "PATCH", {
			day_of_week: day,
			starts_minute: slot.starts_minute,
			ends_minute: slot.ends_minute,
			...(swap ? { swap_with: swap.id } : {}),
			...(crowded.length ? { share_room: true } : {}),
		});
		merge(res.data);
	}, "Pelajaran gagal dipindahkan.");
}

/** What happens when the picked lesson is dropped on an hour. */
function offer(
	day: number,
	slot: Slot,
	here: Entry[],
): { reason: string | null; swap?: Entry } {
	if (!lesson || !pick) return { reason: null };
	if (pick.kind === "move") {
		const moving = pick.entry;
		const reason = blockedReason(board, lesson, day, slot, [moving.id]);
		const other = here[0];
		if (reason && here.length === 1 && other) {
			const swapReason = swapBlocked(board, moving, other, slot);
			return swapReason
				? { reason: swapReason }
				: { reason: null, swap: other };
		}
		return { reason };
	}
	return { reason: blockedReason(board, lesson, day, slot) };
}

function drop(day: number, slot: Slot, here: Entry[]) {
	if (!pick || busy) return;
	const held = pick;
	const { reason, swap } = offer(day, slot, here);
	// A click keeps the subject in hand for its next hour; a drag ends where it is let go.
	if (dragging) endDrag();
	if (reason) {
		clearMessages();
		error = `${reason}. Pilih jam lain.`;
		return;
	}
	if (held.kind === "new") void add(held.assignment, day, slot);
	else void move(held.entry, day, slot, swap);
}

function togglePick(a: Assignment) {
	clearMessages();
	pick =
		pick?.kind === "new" && pick.assignment.id === a.id
			? null
			: { kind: "new", assignment: a };
}

/** Subjects for the hour being filled: usable ones first, finished ones last. */
const choices = $derived.by(() => {
	if (!choose) return [];
	const { day, slot, weeks } = choose;
	return assignments
		.map((a) => ({
			a,
			left: hoursLeft(board.entries, a),
			reason: blockedReason(board, lessonOf(a, weeks), day, slot),
		}))
		.sort(
			(x, y) =>
				Number(Boolean(x.reason)) - Number(Boolean(y.reason)) ||
				Number(x.left === 0) - Number(y.left === 0) ||
				y.left - x.left,
		);
});

async function generate() {
	const scope = auto;
	if (!scope) return;
	const wanted = scope === "class" ? groupId : undefined;
	await run(async () => {
		const res = await write<{ entry_ids: string[]; unplaced: Unplaced[] }>(
			"generate",
			"POST",
			{
				period_id: board.period_id,
				study_group_id: wanted,
			},
		);
		await reload();
		const count = res.data.entry_ids.length;
		undo = res.data.entry_ids;
		unplaced = res.data.unplaced;
		const missed = unplaced.reduce((sum, u) => sum + u.hours, 0);
		notice =
			count === 0
				? "Tidak ada jam yang bisa ditambahkan."
				: missed === 0
					? `${count} jam terisi tanpa bentrok.`
					: `${count} jam terisi, ${missed} jam belum mendapat tempat.`;
	}, "Jadwal gagal diisi otomatis.");
	auto = null;
}

async function undoFill() {
	const ids = undo;
	await run(async () => {
		await write("clear", "POST", {
			period_id: board.period_id,
			entry_ids: ids,
		});
		await reload();
		notice = "Isian otomatis dibatalkan.";
	}, "Isian gagal dibatalkan.");
}

async function clearClass() {
	if (
		!(await confirmDialog({
			title: `Kosongkan jadwal ${group?.name}?`,
			message: `${entries.length} jam pada semester ini dihapus. Guru dan jam mengajar tetap tersimpan.`,
			confirmLabel: "Kosongkan",
		}))
	)
		return;
	await run(async () => {
		await write("clear", "POST", {
			period_id: board.period_id,
			study_group_id: groupId,
		});
		await reload();
		notice = `Jadwal ${group?.name} dikosongkan.`;
	}, "Jadwal gagal dikosongkan.");
}

const otherPeriods = $derived(
	board.periods.filter((p) => p.id !== board.period_id),
);
async function copyPeriod() {
	await run(async () => {
		const res = await write<{
			groups: number;
			assignments: number;
			entries: number;
			rooms_cleared: number;
			missing_groups: string[];
		}>("copy", "POST", {
			from_period_id: copyFrom,
			to_period_id: board.period_id,
		});
		await reload();
		const {
			assignments: a,
			entries: n,
			rooms_cleared,
			missing_groups,
		} = res.data;
		notice =
			(a + n > 0
				? `${n} jadwal dan ${a} penugasan guru disalin.`
				: "Tidak ada yang disalin. Semua sudah ada, atau semester asal masih kosong.") +
			(rooms_cleared
				? ` ${rooms_cleared} jadwal disalin tanpa ruang karena ruangnya sudah dipakai kelas lain.`
				: "") +
			(missing_groups.length
				? ` Kelas yang tidak ditemukan di semester ini: ${missing_groups.join(", ")}.`
				: "");
	}, "Jadwal gagal disalin.");
	copyOpen = false;
}

async function print(all: boolean) {
	printing =
		view === "teacher"
			? (all ? teaching : shownTeacher ? [shownTeacher] : []).map((t) => ({
					title: t.name,
					by: "teacher" as const,
					entries: board.entries.filter((e) => e.employee_id === t.id),
				}))
			: (all ? board.groups : group ? [group] : []).map((g) => ({
					title: g.name,
					by: "class" as const,
					entries: board.entries.filter((e) => e.group_id === g.id),
				}));
	printOpen = false;
	await tick();
	window.print();
}

const steps = $derived([
	{
		done: hasHours,
		label: "Atur jam pelajaran",
		text: "Jam masuk, lama pelajaran, dan istirahat.",
		tab: "hours",
		action: "Atur jam",
	},
	{
		done: board.assignments.length > 0,
		label: "Isi guru dan jam mengajar",
		text: "Siapa mengajar apa, berapa jam per pekan.",
		tab: "teaching",
		action: "Isi guru",
	},
]);
/** Browsers cancel a drag when its source leaves the page, so nothing around it may be replaced. */
function startDrag(
	event: DragEvent,
	id: string,
	next: NonNullable<typeof pick>,
) {
	event.dataTransfer?.setData("text/plain", id);
	dragging = true;
	pick = next;
}

function endDrag() {
	dragging = false;
	pick = null;
}

const pickEntry = (id: string) => {
	const entry = board.entries.find((e) => e.id === id);
	if (entry) {
		clearMessages();
		pick = { kind: "move", entry };
	}
};
</script>

<svelte:window
	onkeydown={(event) => {
		if (event.key === "Escape" && pick) pick = null;
	}}
/>

{#snippet chip(entry: Entry)}
	{@const moving = movingId === entry.id}
	{@const note = moving ? "Tempat sekarang" : [weeksLabel(entry), entry.group_label, entry.room].filter(Boolean).join(" · ")}
	<button
		type="button"
		draggable={canWrite && view === "class" && entry.schedule_mode !== "CUSTOM_DATES"}
		ondragstart={(e) => startDrag(e, entry.id, { kind: "move", entry })}
		ondragend={endDrag}
		onclick={(e) => {
			e.stopPropagation();
			if (moving) pick = null;
			else openId = entry.id;
		}}
		class="flex w-full min-w-0 flex-1 cursor-pointer flex-col justify-center rounded-md border px-2 py-1.5 text-left {moving
			? 'border-dashed border-teal-700 bg-white opacity-60'
			: 'border-teal-200 bg-teal-50 hover:border-teal-600'}"
	>
		<span class="block w-full truncate text-[13px] leading-5 font-semibold text-slate-900">{view === "class" ? entry.subject : entry.group_name}</span>
		<span class="block w-full truncate text-xs text-slate-700">{view === "class" ? (entry.teacher ?? "Belum ada guru") : entry.subject}</span>
		{#if note}<span class="block w-full truncate text-xs text-slate-600">{note}</span>{/if}
	</button>
{/snippet}

{#snippet cell(day: number, slot: Slot)}
	{@const here = entriesIn(entries, day, slot)}
	{@const origin = movingId !== null && here.some((e) => e.id === movingId)}
	{@const deal = pick && !origin && view === "class" ? offer(day, slot, here) : null}
	<!-- svelte-ignore a11y_no_static_element_interactions (dragging also works by keyboard through the buttons inside) -->
	<div
		class="flex min-h-14 flex-1 flex-col gap-1"
		ondragover={(e) => {
			if (deal && !deal.reason) e.preventDefault();
		}}
		ondrop={(e) => {
			e.preventDefault();
			drop(day, slot, here);
		}}
	>
		{#if deal}
			{#if deal.reason}
				<span class="flex flex-1 flex-col justify-center rounded-md bg-slate-100 px-2 py-1 text-xs text-slate-600">
					{#each here as entry (entry.id)}<span class="block truncate font-medium">{entry.subject}</span>{/each}
					{#if !(here.length && deal.reason.startsWith("Sudah terisi"))}<span class="block">{deal.reason.replace(lesson?.teacher ?? "", "Guru").replace("Guru mengajar di", "Guru di")}</span>{/if}
				</span>
			{:else}
				{#each here as entry (entry.id)}
					<span class="block truncate rounded-md bg-slate-100 px-2 py-1 text-xs text-slate-700">{entry.subject}</span>
				{/each}
				<button
					type="button"
					disabled={busy}
					class="min-h-11 flex-1 cursor-pointer rounded-md border border-dashed border-teal-600 bg-white px-1 text-xs font-medium text-teal-800 hover:bg-teal-50 disabled:cursor-wait"
					aria-label="{deal.swap ? `Tukar dengan ${deal.swap.subject}` : `Taruh ${pickName}`}, {dayName(day)} {slot.label}"
					onclick={() => drop(day, slot, here)}
				>{deal.swap ? "Tukar" : "Taruh"}</button>
			{/if}
		{:else}
			{#each here as entry (entry.id)}{@render chip(entry)}{/each}
			{#if here.length === 0}
				{#if canWrite && view === "class"}
					<button
						type="button"
						class="group grid min-h-14 flex-1 cursor-pointer place-items-center rounded-md border border-dashed border-slate-300 text-slate-400 hover:border-teal-600 hover:bg-teal-50 hover:text-teal-800"
						aria-label="Isi {dayName(day)} {slot.label}"
						onclick={() => {
							clearMessages();
							choose = { day, slot, weeks: "ALL" };
						}}
					><Icon name="plus" size={16} /></button>
				{:else}
					<span class="min-h-14 flex-1 rounded-md bg-slate-50"><span class="sr-only">Kosong</span></span>
				{/if}
			{/if}
		{/if}
	</div>
{/snippet}

<div class="print:hidden">
	{#if board.groups.length === 0 || steps.some((s) => !s.done)}
		<section class="rounded-lg border border-slate-200 bg-white p-5">
			<h2 class="text-base font-semibold text-slate-900">{board.groups.length === 0 ? "Belum ada kelas pada semester ini" : "Siapkan dulu, sekali saja"}</h2>
			<p class="mt-1 text-sm text-slate-600">
				{board.groups.length === 0
					? "Buat rombel di menu Akademik, lalu kembali ke halaman ini."
					: "Setelah dua hal ini terisi, jadwal bisa disusun otomatis."}
			</p>
			<ol class="mt-4 space-y-2">
				{#each steps as step, i (step.tab)}
					<li class="flex flex-wrap items-center gap-3 rounded-md border border-slate-200 p-3">
						<span class="grid size-8 shrink-0 place-items-center rounded-full text-sm font-semibold {step.done ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-700'}">
							{#if step.done}<Icon name="check" size={16} /><span class="sr-only">Selesai</span>{:else}{i + 1}{/if}
						</span>
						<span class="min-w-0 flex-1 basis-48">
							<span class="block text-sm font-medium text-slate-900">{step.label}</span>
							<span class="block text-sm text-slate-600">{step.text}</span>
						</span>
						{#if canWrite}
							<Button variant={!step.done && steps.findIndex((s) => !s.done) === i ? "primary" : "secondary"} onclick={() => openTab(step.tab)}>{step.done ? "Ubah" : step.action}</Button>
						{/if}
					</li>
				{/each}
			</ol>
			{#if canWrite && board.groups.length && otherPeriods.length}
				<p class="mt-4 text-sm text-slate-600">
					Sudah pernah menyusun jadwal?
					<button type="button" class="cursor-pointer font-medium text-teal-800 underline" onclick={() => { copyFrom = otherPeriods[0]?.id ?? ""; copyOpen = true; }}>Salin dari semester lain</button>
				</p>
			{/if}
		</section>
	{:else}
		<div class="flex flex-wrap items-center gap-2">
			<div class="flex rounded-md bg-slate-100 p-1" role="group" aria-label="Lihat jadwal menurut">
				{#each [["class", "Kelas"], ["teacher", "Guru"]] as const as [key, label] (key)}
					<button
						type="button"
						aria-pressed={view === key}
						class="min-h-9 cursor-pointer rounded px-3 text-sm font-medium {view === key ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'}"
						onclick={() => { view = key; pick = null; clearMessages(); }}
					>{label}</button>
				{/each}
			</div>
			{#if view === "class"}
				<ClassPicker groups={board.groups} value={groupId} onChange={selectGroup} note={(id) => (leftOf.get(id) ? ` (kurang ${leftOf.get(id)} jam)` : "")} />
			{:else if shownTeacher}
				<ClassPicker groups={teaching} value={shownTeacher.id} onChange={(id) => (teacherId = id)} label="Guru" />
			{/if}
			<div class="flex w-full flex-wrap gap-2 sm:w-auto sm:flex-1 sm:justify-end">
				<Button icon="printer" onclick={() => (printOpen = true)}>Cetak</Button>
				{#if canWrite && view === "class"}
					{#if otherPeriods.length && board.entries.length === 0}
						<Button icon="copy" onclick={() => { copyFrom = otherPeriods[0]?.id ?? ""; copyOpen = true; }}>Salin semester lain</Button>
					{/if}
					{#if entries.length}<Button variant="ghost" onclick={() => void clearClass()} disabled={busy}>Kosongkan</Button>{/if}
					<Button variant="primary" icon="sliders" class="order-first w-full sm:order-none sm:w-auto" reason={allLeft === 0 ? "Semua jam sudah terjadwal" : null} disabled={busy} onclick={() => (auto = left > 0 ? "class" : "all")}>Isi otomatis</Button>
				{/if}
			</div>
		</div>

		<div class="mt-4 space-y-3" aria-live="polite">
			{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
			{#if notice}
				<Banner tone={unplaced.length ? "warning" : "success"} onDismiss={clearMessages}>
					<div class="flex flex-wrap items-center gap-x-4 gap-y-1">
						<span>{notice}</span>
						{#if undo.length}<button type="button" class="cursor-pointer font-semibold underline" disabled={busy} onclick={() => void undoFill()}>Batalkan isian</button>{/if}
					</div>
					{#if unplaced.length}
						<ul class="mt-2 list-disc space-y-0.5 pl-4">
							{#each unplaced.slice(0, 6) as u (u.assignment_id)}
								{@const a = board.assignments.find((x) => x.id === u.assignment_id)}
								{#if a}<li>{a.subject} di {board.groups.find((g) => g.id === a.group_id)?.name}: {u.hours} jam, {UNPLACED_REASON[u.reason] ?? "belum ada tempat"}.</li>{/if}
							{/each}
							{#if unplaced.length > 6}<li>dan {unplaced.length - 6} mapel lain.</li>{/if}
						</ul>
					{/if}
				</Banner>
			{/if}
		</div>

		{#if view === "class"}
			<div class="sticky top-[61px] z-20 mt-3 rounded-lg border border-slate-200 bg-white p-3">
				{#if pick && !dragging}
					<div class="flex flex-wrap items-center gap-2 text-sm">
						<Icon name="map-pin" size={16} class="text-teal-800" />
						<p class="min-w-0 flex-1">
							<strong class="font-semibold">{pickName}</strong>
							{pick.kind === "new" ? `· pilih jam untuk ditaruh (sisa ${hoursLeft(board.entries, pick.assignment)} jam)` : "· pilih jam tujuan"}
						</p>
						<Button size="sm" onclick={() => (pick = null)}>Batal</Button>
					</div>
				{:else if assignments.length === 0}
					<div class="flex flex-wrap items-center gap-3 text-sm text-slate-700">
						<p class="min-w-0 flex-1">{group?.name} belum punya guru dan jam mengajar.</p>
						{#if canWrite}<Button size="sm" onclick={() => openTab("teaching")}>Isi guru</Button>{/if}
					</div>
				{:else if waiting.length === 0}
					<p class="flex items-center gap-2 text-sm text-slate-700"><Icon name="check-circle" size={17} class="text-teal-700" />Semua {target} jam {group?.name} sudah terjadwal.</p>
				{:else}
					<div class="flex flex-wrap items-center gap-2">
						<p class="mr-1 text-sm text-slate-700"><strong class="font-semibold text-slate-900 tabular-nums">{left}</strong> jam belum terjadwal</p>
						{#each waiting as { a, left: hours } (a.id)}
							<button
								type="button"
								disabled={!canWrite || busy}
								draggable={canWrite}
								ondragstart={(e) => startDrag(e, a.id, { kind: "new", assignment: a })}
								ondragend={endDrag}
								onclick={() => togglePick(a)}
								title="{a.teacher}, {placedHours(board.entries, a)} dari {a.weekly_hours} jam"
								class="inline-flex min-h-11 max-w-full cursor-pointer items-center gap-2 rounded-md border border-slate-300 bg-white px-3 text-sm text-slate-900 hover:border-teal-600 hover:bg-teal-50 disabled:cursor-default sm:min-h-9"
							>
								<span class="truncate">{a.subject}{a.group_label ? ` (${a.group_label})` : ""}</span>
								<span class="rounded bg-amber-100 px-1.5 text-xs font-semibold text-amber-900 tabular-nums">{hours}</span>
							</button>
						{/each}
					</div>
				{/if}
			</div>
		{/if}

		<!-- Tablet and desktop: the whole week. -->
		<div class="mt-3 hidden overflow-x-auto rounded-lg border border-slate-200 bg-white md:block">
			<table class="w-full min-w-[720px] table-fixed border-collapse text-sm">
				<caption class="sr-only">Jadwal pekanan {view === "class" ? group?.name : shownTeacher?.name}</caption>
				<colgroup><col class="w-[92px]" />{#each days as day (day)}<col />{/each}</colgroup>
				<thead>
					<tr class="border-b border-slate-200 bg-slate-50 text-slate-700">
						<th scope="col" class="px-3 py-2.5 text-left text-xs font-semibold">Jam</th>
						{#each days as day (day)}<th scope="col" class="px-1.5 py-2.5 text-center text-xs font-semibold">{dayName(day)}</th>{/each}
					</tr>
				</thead>
				<tbody>
					{#each rows as row (row.kind === "lesson" ? row.number : row.key)}
						{#if row.kind === "break"}
							<tr class="border-b border-slate-100 bg-slate-50 text-xs text-slate-600">
								<td class="px-3 py-1.5"></td>
								{#each row.cells as slots, i (days[i])}
									<td class="px-1.5 py-1.5 text-center">
										{#each slots as slot (slot.starts_minute)}<span class="block truncate" title={clockRange(slot.starts_minute, slot.ends_minute)}>{slot.label}</span>{/each}
									</td>
								{/each}
							</tr>
						{:else}
							{@const usual = row.cells.find(Boolean)}
							<tr class="border-b border-slate-100 last:border-0">
								<th scope="row" class="px-3 py-1.5 text-left align-top font-normal">
									<span class="block font-semibold text-slate-900">{row.number}</span>
									{#if usual}<span class="block text-xs whitespace-nowrap text-slate-600 tabular-nums">{clockRange(usual.starts_minute, usual.ends_minute)}</span>{/if}
								</th>
								{#each row.cells as slot, i (days[i])}
									<td class="h-px px-1 py-1 align-top">
										{#if slot}
										<div class="flex h-full flex-col">
											{#if usual && (slot.starts_minute !== usual.starts_minute || slot.ends_minute !== usual.ends_minute)}
												<span class="block pb-0.5 text-center text-[11px] text-slate-600 tabular-nums">{clockRange(slot.starts_minute, slot.ends_minute)}</span>
											{/if}
											{@render cell(days[i] as number, slot)}
										</div>
										{/if}
									</td>
								{/each}
							</tr>
						{/if}
					{/each}
				</tbody>
			</table>
		</div>

		<!-- Phone: one day at a time. -->
		<div class="mt-3 md:hidden">
			<div class="grid gap-1" style="grid-template-columns: repeat({days.length}, minmax(0, 1fr))" role="group" aria-label="Pilih hari">
				{#each days as day (day)}
					<button
						type="button"
						aria-pressed={shownDay === day}
						aria-label={dayName(day)}
						class="min-h-11 cursor-pointer rounded-md text-sm font-medium {shownDay === day ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-700'}"
						onclick={() => (mobileDay = day)}
					>{dayName(day).slice(0, 3)}</button>
				{/each}
			</div>
			<ol class="mt-2 divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each rows as row (row.kind === "lesson" ? row.number : row.key)}
					{@const i = days.indexOf(shownDay)}
					{#if row.kind === "break"}
						{#each row.cells[i] ?? [] as slot (slot.starts_minute)}
							<li class="flex gap-3 bg-slate-50 px-3 py-2 text-xs text-slate-600"><span class="w-20 shrink-0 tabular-nums">{clockRange(slot.starts_minute, slot.ends_minute)}</span>{slot.label}</li>
						{/each}
					{:else if row.cells[i]}
						{@const slot = row.cells[i] as Slot}
						<li class="flex gap-3 px-3 py-2">
							<span class="w-20 shrink-0 pt-1"><span class="block text-sm font-semibold text-slate-900">Jam {row.number}</span><span class="block text-xs text-slate-600 tabular-nums">{clockRange(slot.starts_minute, slot.ends_minute)}</span></span>
							<div class="min-w-0 flex-1">{@render cell(shownDay, slot)}</div>
						</li>
					{/if}
				{/each}
			</ol>
		</div>

		{#if outside.length}
			<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold text-slate-900">Di luar jam pelajaran</h2>
				<p class="text-sm text-slate-600">Jadwal ini tidak cocok dengan jam pelajaran sekarang. Buka untuk memindahkan atau menghapusnya.</p>
				<ul class="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
					{#each outside as entry (entry.id)}
						<li>
							<p class="mb-1 text-xs text-slate-600 tabular-nums">{entry.schedule_mode === "CUSTOM_DATES" ? entry.specific_dates.join(", ") : dayName(entry.day_of_week)}, {clockRange(entry.starts_minute, entry.ends_minute)}</p>
							{@render chip(entry)}
						</li>
					{/each}
				</ul>
			</section>
		{/if}
	{/if}
</div>

{#each printing as sheet, i (i)}
	<PrintSheet {...sheet} {board} {periodName} first={i === 0} />
{/each}

<Dialog open={Boolean(choose)} size="sm" title={choose ? `${dayName(choose.day)}, ${choose.slot.label}` : ""} description={choose ? `${group?.name} · ${clockRange(choose.slot.starts_minute, choose.slot.ends_minute)}` : undefined} onClose={() => (choose = null)}>
	{#if choices.length === 0}
		<p class="text-sm text-slate-600">{group?.name} belum punya guru dan jam mengajar.</p>
		<div class="mt-3"><Button onclick={() => { choose = null; openTab("teaching"); }}>Isi guru</Button></div>
	{:else}
		<ul class="-mx-2 space-y-0.5">
			{#each choices as { a, left: hours, reason } (a.id)}
				<li>
					<button
						type="button"
						disabled={Boolean(reason) || busy}
						class="flex min-h-12 w-full cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-left hover:bg-teal-50 disabled:cursor-not-allowed disabled:hover:bg-transparent"
						onclick={() => {
							const at = choose;
							choose = null;
							if (at) void add(a, at.day, at.slot, at.weeks);
						}}
					>
						<span class="min-w-0 flex-1">
							<span class="block truncate text-sm font-medium {reason ? 'text-slate-500' : 'text-slate-900'}">{a.subject}{a.group_label ? ` (${a.group_label})` : ""}</span>
							<span class="block text-xs text-slate-600">{reason ?? a.teacher}</span>
						</span>
						<span class="shrink-0 text-xs text-slate-600 tabular-nums">{hours ? `sisa ${hours} jam` : "sudah cukup"}</span>
					</button>
				</li>
			{/each}
		</ul>
	{/if}
</Dialog>

{#if opened}
	<EntryDialog
		{board}
		entry={opened}
		{canWrite}
		onChanged={merge}
		onRemoved={(id) => {
			board.entries = board.entries.filter((e) => e.id !== id);
			openId = null;
		}}
		onMove={() => {
			const id = openId;
			view = "class";
			if (opened) groupId = opened.group_id;
			openId = null;
			if (id) pickEntry(id);
		}}
		onAddHere={(slot) => {
			const entry = opened;
			openId = null;
			if (!entry) return;
			view = "class";
			groupId = entry.group_id;
			const weeks = weeksOf(entry);
			choose = { day: entry.day_of_week, slot, weeks: weeks === "ODD" ? "EVEN" : weeks === "EVEN" ? "ODD" : "ALL" };
		}}
		onClose={() => (openId = null)}
	/>
{/if}

<Dialog open={auto !== null} size="sm" title="Isi jadwal otomatis" onClose={() => (auto = null)}>
	<fieldset class="space-y-2">
		<legend class="mb-2 text-sm text-slate-700">Jam kosong diisi tanpa bentrok guru dan mengikuti hari hadirnya. Yang sudah Anda susun tidak berubah.</legend>
		{#each [["class", `${group?.name ?? "Kelas ini"} saja`, left], ["all", "Semua kelas", allLeft]] as const as [key, label, hours] (key)}
			<label class="flex min-h-12 cursor-pointer items-center gap-3 rounded-md border px-3 {auto === key ? 'border-teal-700 bg-teal-50' : 'border-slate-300'} {hours === 0 ? 'opacity-60' : ''}">
				<input type="radio" name="auto-scope" class="accent-teal-700" checked={auto === key} disabled={hours === 0} onchange={() => (auto = key)} />
				<span class="flex-1 text-sm font-medium text-slate-900">{label}</span>
				<span class="text-xs text-slate-600 tabular-nums">{hours ? `${hours} jam` : "sudah lengkap"}</span>
			</label>
		{/each}
	</fieldset>
	{#snippet footer()}
		<Button onclick={() => (auto = null)} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => void generate()}>Isi sekarang</Button>
	{/snippet}
</Dialog>

<Dialog open={copyOpen} size="sm" title="Salin dari semester lain" onClose={() => (copyOpen = false)}>
	<label class="block text-sm">
		<span class="mb-1 block font-medium text-slate-800">Semester asal</span>
		<select class={controlClass} bind:value={copyFrom}>
			{#each otherPeriods as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
		</select>
	</label>
	<p class="mt-3 text-sm text-slate-600">Guru, jam mengajar, dan jadwal disalin ke kelas yang namanya sama di {periodName}. Isian yang sudah ada tidak ditimpa.</p>
	{#snippet footer()}
		<Button onclick={() => (copyOpen = false)} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => void copyPeriod()}>Salin</Button>
	{/snippet}
</Dialog>

<Dialog open={printOpen} size="sm" title="Cetak jadwal" description="Satu halaman untuk setiap {view === 'class' ? 'kelas' : 'guru'}." onClose={() => (printOpen = false)}>
	<div class="grid gap-2">
		<Button full onclick={() => void print(false)}>{view === "class" ? group?.name : shownTeacher?.name}</Button>
		<Button full onclick={() => void print(true)}>{view === "class" ? `Semua kelas (${board.groups.length})` : `Semua guru (${teaching.length})`}</Button>
	</div>
</Dialog>
