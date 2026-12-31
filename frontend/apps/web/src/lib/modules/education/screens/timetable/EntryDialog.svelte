<script lang="ts">
// One scheduled lesson: room, alternating weeks, moving, removing, and a substitute teacher.
import { untrack } from "svelte";
import { session } from "#lib";
import { dayDateId, dateLongId, isoDate } from "../../../../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
} from "../../../../shared/ui/index";
import {
	type Board,
	clockRange,
	dayName,
	type Entry,
	lessonDates,
	lessonsOf,
	roomTaken,
	roomTakenText,
	type Slot,
	substituteBusy,
	type Weeks,
	weeksLabel,
	weeksOf,
} from "./timetable";

const {
	board,
	entry,
	canWrite,
	onChanged,
	onRemoved,
	onMove,
	onAddHere,
	onClose,
}: {
	board: Board;
	entry: Entry;
	canWrite: boolean;
	onChanged: (entries: Entry[]) => void;
	onRemoved: (id: string) => void;
	onMove: () => void;
	onAddHere: (slot: Slot) => void;
	onClose: () => void;
} = $props();

const uid = $props.id();
const initial = untrack(() => entry);
let room = $state(initial.room ?? "");
let weeks = $state<Weeks | null>(weeksOf(initial));
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let away = $state(false);
const today = isoDate(new Date());
/** Only dates the lesson takes place on; a past one can still be recorded. */
const dates = untrack(() =>
	lessonDates(
		initial,
		board.periods.find((p) => p.id === initial.period_id),
	),
);
let date = $state(dates.find((d) => d >= today) ?? dates.at(-1) ?? "");
let substitute = $state("");
let reason = $state("");

const slot = $derived(
	lessonsOf(board, entry.day_of_week).find(
		(s) => s.starts_minute === entry.starts_minute,
	),
);
const changed = $derived(
	room.trim() !== (entry.room ?? "") || weeks !== weeksOf(entry),
);
/** The same hour can take another lesson: the other weeks, or another student group. */
const shareable = $derived(
	Boolean(slot) &&
		((weeksOf(entry) ?? "ALL") !== "ALL" || Boolean(entry.group_label)),
);
const roomUser = $derived(
	entry.schedule_mode === "CUSTOM_DATES" || (entry.room_shared && !changed)
		? null
		: roomTaken(board, { room, weeks, day: entry.day_of_week }, entry, [
				entry.id,
			]),
);

async function run(work: () => Promise<void>, fallback: string) {
	busy = true;
	error = null;
	notice = null;
	try {
		await work();
	} catch (e) {
		error = e instanceof Error ? e.message : fallback;
	} finally {
		busy = false;
	}
}
const path = $derived(
	`/academic/timetable/entries/${encodeURIComponent(entry.id)}`,
);

async function save() {
	const taken = roomUser;
	if (
		taken &&
		!(await confirmDialog({
			title: "Pakai ruang bersama?",
			message: `${roomTakenText(room, taken)} Lanjutkan bila kedua kelas memang belajar di ruang yang sama.`,
			confirmLabel: "Pakai bersama",
			tone: "primary",
		}))
	)
		return;
	await run(async () => {
		const res = await session.client.apiWrite<Entry[]>(path, {
			method: "PATCH",
			body: JSON.stringify({
				room: room.trim() || null,
				...(weeks && weeks !== weeksOf(entry) ? { weeks } : {}),
				...(taken ? { share_room: true } : {}),
			}),
		});
		onChanged(res.data);
		onClose();
	}, "Perubahan gagal disimpan.");
}

async function remove() {
	if (
		!(await confirmDialog({
			title: `Hapus ${entry.subject} dari jadwal?`,
			message: `${dayName(entry.day_of_week)} ${clockRange(entry.starts_minute, entry.ends_minute)} di ${entry.group_name} menjadi kosong. Catatan guru pengganti pada jam ini ikut terhapus.`,
		}))
	)
		return;
	await run(async () => {
		await session.client.apiWrite(path, { method: "DELETE" });
		onRemoved(entry.id);
	}, "Jadwal gagal dihapus.");
}

const saveSubstitute = () =>
	run(async () => {
		if (!substitute) throw new Error("Pilih guru pengganti.");
		await session.client.apiWrite(
			`/academic/schedules/${encodeURIComponent(entry.id)}/substitutions`,
			{
				method: "POST",
				body: JSON.stringify({
					substitute_employee_id: substitute,
					substitute_date: date,
					reason: reason.trim() || undefined,
				}),
			},
		);
		notice = `${board.teachers.find((t) => t.id === substitute)?.name} menggantikan pada ${dateLongId(date)}.`;
		away = false;
		substitute = "";
		reason = "";
	}, "Guru pengganti gagal disimpan.");

const candidates = $derived(
	board.teachers
		.filter((t) => t.id !== entry.employee_id)
		.map((t) => ({ ...t, busy: date ? substituteBusy(board, entry, t.id, date) : null })),
);
// Another date can make the chosen teacher unavailable.
$effect(() => {
	if (candidates.find((t) => t.id === substitute)?.busy) substitute = "";
});
</script>

<Dialog
	open
	title={entry.subject}
	description="{entry.group_name} · {entry.schedule_mode === 'CUSTOM_DATES' ? 'Tanggal tertentu' : dayName(entry.day_of_week)}, {clockRange(entry.starts_minute, entry.ends_minute)}"
	{onClose}
>
	<div class="space-y-4">
		<p class="text-sm text-slate-700">Guru: <strong class="font-semibold text-slate-900">{entry.teacher ?? "belum ada"}</strong>{entry.group_label ? ` · Kelompok ${entry.group_label}` : ""}</p>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		{#if notice}<Banner tone="success">{notice}</Banner>{/if}

		{#if canWrite}
			<div class="flex flex-wrap gap-2">
				{#if entry.schedule_mode !== "CUSTOM_DATES"}<Button icon="calendar" onclick={onMove}>Pindah jam</Button>{/if}
				<Button icon="repeat" onclick={() => (away = !away)}>Guru pengganti</Button>
				{#if shareable && slot}<Button icon="plus" onclick={() => slot && onAddHere(slot)}>Tambah di jam ini</Button>{/if}
			</div>

			{#if away}
				<section class="space-y-3 rounded-md border border-slate-200 bg-slate-50 p-3">
					<div class="grid gap-3 sm:grid-cols-2">
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Tanggal</span>
							<select class={controlClass} bind:value={date} disabled={!dates.length}>
								{#each dates as option (option)}<option value={option}>{dayDateId(option)}{option === today ? " (hari ini)" : ""}</option>{:else}<option value="">Tidak ada tanggal di semester ini</option>{/each}
							</select>
						</label>
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Digantikan oleh</span>
							<select class={controlClass} bind:value={substitute}>
								<option value="" disabled>Pilih guru</option>
								{#each candidates as teacher (teacher.id)}
									<option value={teacher.id} disabled={Boolean(teacher.busy)}>{teacher.name}{teacher.busy ? ` (${teacher.busy})` : ""}</option>
								{/each}
							</select>
						</label>
					</div>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Alasan (opsional)</span>
						<input class={controlClass} maxlength="200" bind:value={reason} placeholder="Mis. sakit" />
					</label>
					<Button variant="primary" loading={busy} reason={!date ? "Pelajaran ini tidak punya tanggal di semester ini" : !substitute ? "Pilih guru pengganti dulu" : null} onclick={() => void saveSubstitute()}>Simpan pengganti</Button>
				</section>
			{/if}

			<div>
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Ruang (opsional)</span>
					<input class={controlClass} list="{uid}-rooms" maxlength="60" bind:value={room} placeholder="Kosongkan bila di kelas sendiri" aria-describedby="{uid}-room-note" />
					<datalist id="{uid}-rooms">{#each board.rooms as option (option.name)}<option value={option.name}></option>{/each}</datalist>
				</label>
				<p id="{uid}-room-note" class="mt-1.5 text-xs" aria-live="polite">
					{#if roomUser}<span class="font-medium text-amber-800">{roomTakenText(room, roomUser)}</span>
					{:else if entry.room_shared && !changed}<span class="text-slate-600">Ruang ini dipakai bersama kelas lain.</span>{/if}
				</p>
			</div>
			{#if weeks}
				<fieldset>
					<legend class="mb-1 text-sm font-medium text-slate-800">Berlaku</legend>
					<div class="grid grid-cols-3 gap-2">
						{#each [["ALL", "Tiap pekan"], ["ODD", "Pekan ganjil"], ["EVEN", "Pekan genap"]] as const as [value, label] (value)}
							<label class="flex min-h-11 cursor-pointer items-center justify-center rounded-md border px-2 text-center text-sm font-medium has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700 {weeks === value ? 'border-teal-700 bg-teal-50 text-teal-900' : 'border-slate-300 text-slate-700'}">
								<input type="radio" name="{uid}-weeks" class="sr-only" {value} bind:group={weeks} />{label}
							</label>
						{/each}
					</div>
					{#if weeks !== "ALL"}<p class="mt-1.5 text-xs text-slate-600">Pekan dihitung dari awal semester. Pekan satunya bisa diisi mapel lain.</p>{/if}
				</fieldset>
			{:else}
				<p class="text-sm text-slate-600">Berlaku: {weeksLabel(entry)}. Pola ini diubah lewat Daftar jadwal.</p>
			{/if}
		{:else}
			<dl class="grid grid-cols-2 gap-3 text-sm">
				<div><dt class="text-slate-600">Ruang</dt><dd class="font-medium text-slate-900">{entry.room ?? "Kelas sendiri"}</dd></div>
				<div><dt class="text-slate-600">Berlaku</dt><dd class="font-medium text-slate-900">{weeksLabel(entry) ?? "Tiap pekan"}</dd></div>
			</dl>
		{/if}
	</div>
	{#snippet footer()}
		{#if canWrite}
			<Button variant="danger" icon="trash" disabled={busy} onclick={() => void remove()}>Hapus</Button>
			<span class="flex-1"></span>
			<Button onclick={onClose}>Batal</Button>
			<Button variant="primary" loading={busy} disabled={!changed} onclick={() => void save()}>Simpan</Button>
		{:else}
			<Button onclick={onClose}>Tutup</Button>
		{/if}
	{/snippet}
</Dialog>
