<script lang="ts">
// The screen of a kiosk in a hall. A card reader types the card number and presses Enter, so the
// page collects key presses itself; there is no account and no menu to leave it.
import { EdutrenApiError } from "@edutren/api-client";
import { onDestroy, onMount } from "svelte";
import { session } from "#lib";
import { dateId, enumLabel, minutesToClock, rupiah, timeId } from "../../../shared/core/format";
import { controlMonoClass, fieldLabelClass, fieldLabelTextClass } from "../../../shared/ui/form/control";
import { Banner, Button, Icon } from "../../../shared/ui/index";
import Logo from "../../../shared/ui/Logo.svelte";

const CODE_KEY = "edutren_kiosk_code";
const CLEAR_AFTER_MS = 20_000;
const BEAT_MS = 4 * 60_000;

interface Place {
	name: string;
	place: string;
	features: string[];
}
interface DayRecord {
	status: string;
	check_in: string;
	check_out: string | null;
}
interface Scan {
	holder_name: string;
	balance: { balance_minor: number; status: string } | null;
	lessons: { subject: string; starts_minute: number; ends_minute: number; room: string | null }[] | null;
	attendance: DayRecord | null;
	can_press: boolean;
}

let code = $state("");
let draft = $state("");
let place = $state<Place | null>(null);
let ready = $state(false);
let offline = $state(false);
let pairError = $state<string | null>(null);
let busy = $state(false);
let result = $state.raw<Scan | null>(null);
let message = $state<{ tone: "danger" | "success"; text: string } | null>(null);
let now = $state(new Date());

// The number of the card on the reader stays in memory only, until the result is cleared.
let card = "";
let typed = "";
let typedAt = 0;
let clearing: ReturnType<typeof setTimeout> | undefined;

const post = async <T,>(path: string, body: Record<string, string>) =>
	(await session.client.apiWrite<T>(`/public/kiosk/${path}`, { method: "POST", body: JSON.stringify(body) })).data;
const textOf = (e: unknown, otherwise: string) => (e instanceof EdutrenApiError ? e.message : otherwise);

async function connect(value: string) {
	try {
		place = await post<Place>("session", { code: value });
		code = value;
		offline = false;
		pairError = null;
		localStorage.setItem(CODE_KEY, value);
	} catch (e) {
		if (e instanceof EdutrenApiError && e.body.code === "KIOSK_NOT_PAIRED") {
			localStorage.removeItem(CODE_KEY);
			place = null;
			code = "";
			pairError = e.message;
		} else {
			offline = true;
			if (!place) pairError = "Server belum bisa dihubungi. Dicoba lagi otomatis.";
		}
	}
}

async function pair(event: SubmitEvent) {
	event.preventDefault();
	const value = draft.trim().toUpperCase();
	if (!value || busy) return;
	busy = true;
	await connect(value);
	busy = false;
}

function clear() {
	clearTimeout(clearing);
	result = null;
	message = null;
	card = "";
}
function clearLater() {
	clearTimeout(clearing);
	clearing = setTimeout(clear, CLEAR_AFTER_MS);
}

async function scan(value: string) {
	if (busy || !code) return;
	busy = true;
	message = null;
	result = null;
	card = value;
	try {
		result = await post<Scan>("scan", { code, card: value });
	} catch (e) {
		message = { tone: "danger", text: textOf(e, "Server belum bisa dihubungi. Coba lagi.") };
	} finally {
		busy = false;
		clearLater();
	}
}

async function press() {
	if (busy || !result) return;
	busy = true;
	message = null;
	try {
		const record = await post<DayRecord>("attendance", { code, card });
		result = { ...result, attendance: record, can_press: false };
		message = {
			tone: "success",
			text: record.check_out
				? `Pulang tercatat pukul ${timeId(record.check_out)}.`
				: `Hadir tercatat pukul ${timeId(record.check_in)}.`,
		};
	} catch (e) {
		message = { tone: "danger", text: textOf(e, "Presensi gagal dicatat. Coba lagi.") };
	} finally {
		busy = false;
		clearLater();
	}
}

/** A reader types far faster than a person; a pause starts a new card. */
function onKey(event: KeyboardEvent) {
	if (!place || event.ctrlKey || event.metaKey || event.altKey) return;
	const at = Date.now();
	if (at - typedAt > 1_500) typed = "";
	typedAt = at;
	if (event.key === "Enter") {
		const value = typed.trim();
		typed = "";
		if (value.length >= 4) {
			event.preventDefault();
			void scan(value);
		}
	} else if (event.key.length === 1) {
		typed += event.key;
	}
}

let beat: ReturnType<typeof setInterval> | undefined;
let tick: ReturnType<typeof setInterval> | undefined;
let retry: ReturnType<typeof setInterval> | undefined;
onMount(async () => {
	const saved = localStorage.getItem(CODE_KEY);
	if (saved) {
		code = saved;
		await connect(saved);
	}
	ready = true;
	beat = setInterval(() => void (code && connect(code)), BEAT_MS);
	retry = setInterval(() => void (offline && code && connect(code)), 15_000);
	tick = setInterval(() => (now = new Date()), 1_000);
});
onDestroy(() => {
	for (const timer of [beat, tick, retry]) clearInterval(timer);
	clearTimeout(clearing);
});

const offers = $derived(
	[
		place?.features.includes("ATTENDANCE") && "mencatat kehadiran",
		place?.features.includes("SCHEDULE") && "melihat jadwal hari ini",
		place?.features.includes("BALANCE") && "melihat saldo dompet",
	].filter(Boolean),
);
</script>

<svelte:window onkeydown={onKey} />
<svelte:head><title>Anjungan · Edutren</title></svelte:head>

<main class="flex min-h-svh flex-col bg-slate-50 text-slate-900">
	<header class="flex items-center justify-between gap-4 border-b border-slate-200 bg-white px-6 py-4">
		<div class="flex min-w-0 items-center gap-4">
			<Logo class="h-8 w-auto shrink-0" />
			{#if place}<div class="min-w-0"><p class="truncate font-semibold">{place.place}</p><p class="truncate text-sm text-slate-600">{place.name}</p></div>{/if}
		</div>
		<p class="shrink-0 text-right"><span class="block text-2xl font-semibold tabular-nums">{timeId(now)}</span><span class="text-sm text-slate-600">{dateId(now)}</span></p>
	</header>

	<div class="mx-auto flex w-full max-w-3xl flex-1 flex-col justify-center gap-6 px-6 py-8">
		{#if !ready}
			<p class="text-center text-slate-600" role="status">Menghubungkan anjungan…</p>
		{:else if !place}
			<form class="mx-auto w-full max-w-md space-y-4 rounded-lg border border-slate-200 bg-white p-6" onsubmit={pair}>
				<h1 class="text-xl font-semibold">Hubungkan anjungan ini</h1>
				<p class="text-sm text-slate-700">Masukkan kode perangkat dari menu Anjungan di ruang kerja admin.</p>
				{#if pairError}<Banner tone="danger">{pairError}</Banner>{/if}
				<label class={fieldLabelClass}>
					<span class={fieldLabelTextClass}>Kode perangkat</span>
					<input class="{controlMonoClass} uppercase" autocomplete="off" autocapitalize="characters" spellcheck="false" required bind:value={draft} />
				</label>
				<Button type="submit" variant="primary" full loading={busy}>Hubungkan</Button>
			</form>
		{:else}
			{#if offline}<Banner tone="warning">Sambungan ke server terputus. Dicoba lagi otomatis.</Banner>{/if}
			{#if message}<div class="text-lg" role="status"><Banner tone={message.tone}>{message.text}</Banner></div>{/if}
			{#if result}
				<section class="space-y-5 rounded-lg border border-slate-200 bg-white p-6">
					<h1 class="text-3xl font-semibold">{result.holder_name}</h1>
					{#if result.attendance}
						<p class="text-lg">
							{#if result.attendance.status !== "PRESENT"}Hari ini tercatat {enumLabel(result.attendance.status).toLowerCase()}.
							{:else}Datang {timeId(result.attendance.check_in)}{result.attendance.check_out ? `, pulang ${timeId(result.attendance.check_out)}` : ""}{/if}
						</p>
					{/if}
					{#if result.balance}
						<p class="text-lg">Saldo dompet <span class="font-semibold tabular-nums">{rupiah(result.balance.balance_minor)}</span>{result.balance.status === "FROZEN" ? " (dibekukan)" : ""}</p>
					{/if}
					{#if result.lessons}
						<div>
							<h2 class="font-semibold">Jadwal hari ini</h2>
							{#if result.lessons.length}
								<ul class="mt-1 divide-y divide-slate-100">
									{#each result.lessons as lesson, i (i)}
										<li class="flex gap-4 py-2 text-lg"><span class="w-32 shrink-0 text-slate-600 tabular-nums">{minutesToClock(lesson.starts_minute)}-{minutesToClock(lesson.ends_minute)}</span><span>{lesson.subject}{lesson.room ? `, ${lesson.room}` : ""}</span></li>
									{/each}
								</ul>
							{:else}
								<p class="text-slate-700">Tidak ada jadwal hari ini.</p>
							{/if}
						</div>
					{/if}
					<div class="flex flex-wrap gap-3">
						{#if result.can_press}
							<Button variant="primary" loading={busy} class="min-h-14 px-8 text-lg" onclick={() => void press()}>{result.attendance ? "Catat pulang" : "Catat hadir"}</Button>
						{/if}
						<Button class="min-h-14 px-8 text-lg" onclick={clear}>Selesai</Button>
					</div>
				</section>
			{:else}
				<div class="flex flex-col items-center gap-4 text-center">
					<span class="grid size-24 place-items-center rounded-full bg-teal-50 text-teal-800"><Icon name="id-card" size={48} /></span>
					<h1 class="text-3xl font-semibold">{busy ? "Membaca kartu…" : "Tempelkan kartu Anda"}</h1>
					{#if offers.length}<p class="max-w-md text-lg text-slate-700">Untuk {offers.join(", ")}.</p>{/if}
				</div>
			{/if}
		{/if}
	</div>
</main>
