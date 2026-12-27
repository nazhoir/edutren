<script lang="ts">
// Timetable: the weekly board, who teaches what for how many hours, and the bell times.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../../../../app/shell/sessionNav";
import { moduleByCode } from "../../../index";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	confirmDialog,
	PageHeader,
	Tabs,
} from "../../../../shared/ui/index";
import BellTimes from "./BellTimes.svelte";
import TeachingHours from "./TeachingHours.svelte";
import type { Board } from "./timetable";
import WeekBoard from "./WeekBoard.svelte";

const { code, viewKey }: { code: string; viewKey: string } = $props();

const TABS = [
	{ key: "board", label: "Jadwal" },
	{ key: "teaching", label: "Guru & jam mengajar" },
	{ key: "hours", label: "Jam pelajaran" },
];

let board = $state<Board | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let tab = $state("board");
let groupId = $state("");
/** Set by the tab with unsaved input, so leaving it asks first. */
let dirty = $state(false);

const canWrite = $derived(
	Boolean(board?.can_manage) &&
		session.mayWrite(code, "post", "academic/timetable/entries"),
);
const period = $derived(board?.periods.find((p) => p.id === board?.period_id));

async function load(periodId = board?.period_id ?? "") {
	error = null;
	try {
		const res = await session.client.apiList<{ data: Board }>(
			"/academic/timetable",
			periodId ? `period_id=${encodeURIComponent(periodId)}` : "",
		);
		board = res.data;
		if (!res.data.groups.some((g) => g.id === groupId))
			groupId = res.data.groups[0]?.id ?? "";
	} catch (e) {
		error = e instanceof Error ? e.message : "Jadwal gagal dimuat.";
	}
}

async function mayLeave(): Promise<boolean> {
	if (!dirty) return true;
	const leave = await confirmDialog({
		title: "Buang perubahan?",
		message: "Perubahan di halaman ini belum disimpan.",
		confirmLabel: "Buang perubahan",
		cancelLabel: "Lanjut mengisi",
	});
	if (leave) dirty = false;
	return leave;
}

async function openTab(key: string) {
	if (key === tab || !(await mayLeave())) return;
	tab = key;
	notice = null;
}

async function choosePeriod(
	event: Event & { currentTarget: HTMLSelectElement },
) {
	const select = event.currentTarget;
	const next = select.value;
	if (!(await mayLeave())) {
		select.value = board?.period_id ?? "";
		return;
	}
	await load(next);
}

onMount(() => {
	if (viewKey === "jam-pelajaran") tab = "hours";
	void load();
});
</script>

<svelte:window
	onbeforeunload={(event) => {
		if (dirty) event.preventDefault();
	}}
/>

<div class="print:hidden">
	<PageHeader
		title="Jadwal pekanan"
		description={board && !canWrite
			? "Jadwal tiap kelas dan tiap guru."
			: "Susun jadwal tiap kelas. Guru yang bentrok ditandai sebelum Anda menaruh pelajaran."}
		icon="calendar"
		crumbs={[
			homeCrumb(),
			{ label: moduleByCode(code)?.label ?? "Jadwal", href: `/modules/${code}` },
			{ label: "Jadwal pekanan" },
		]}
	>
		{#snippet actions()}
			{#if board && board.periods.length}
				<label class="flex w-full items-center gap-2 text-sm text-slate-700 sm:w-auto">
					<span class="shrink-0">Semester</span>
					<select class="{controlClass} sm:w-64" value={board.period_id} onchange={choosePeriod}>
						{#each board.periods as p (p.id)}
							<option value={p.id}>{p.name}{p.is_active ? " (aktif)" : ""}</option>
						{/each}
					</select>
				</label>
			{/if}
		{/snippet}
	</PageHeader>
	<Tabs tabs={TABS} active={tab} onChange={(key) => void openTab(key)} label="Bagian jadwal" />
	{#if notice}
		<div class="mb-4"><Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner></div>
	{/if}
</div>

{#if error && !board}
	<ErrorState message={error} onRetry={() => load()} />
{:else if !board}
	<LoadingState label="Memuat jadwal…" />
{:else}
	{#if error}
		<div class="mb-4 print:hidden"><Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner></div>
	{/if}
	{#if tab === "hours"}
		<BellTimes
			{board}
			{canWrite}
			onDirty={(value) => (dirty = value)}
			onSaved={async (message) => {
				dirty = false;
				await load();
				notice = message;
			}}
		/>
	{:else if tab === "teaching"}
		<TeachingHours
			{board}
			{canWrite}
			{groupId}
			onGroup={async (id) => {
				if (await mayLeave()) groupId = id;
			}}
			onDirty={(value) => (dirty = value)}
			onSaved={async (message) => {
				dirty = false;
				await load();
				notice = message;
			}}
			onDays={(id, days) => {
				if (board) board.teacher_days = { ...board.teacher_days, [id]: days };
			}}
			onCode={(id, code) => {
				if (board) board.teacher_codes = { ...board.teacher_codes, [id]: code };
			}}
		/>
	{:else}
		<WeekBoard
			bind:board
			bind:groupId
			{canWrite}
			periodName={period?.name ?? ""}
			reload={load}
			openTab={(key) => void openTab(key)}
		/>
	{/if}
{/if}
