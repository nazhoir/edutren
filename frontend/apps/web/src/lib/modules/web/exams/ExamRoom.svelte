<script lang="ts">
// The exam itself: one question at a time, answers saved while working, and the server's clock.
import { EdutrenApiError } from "@edutren/api-client";
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount, tick } from "svelte";
import { SvelteSet } from "svelte/reactivity";
import { session } from "#lib";
import { num } from "../../../shared/core/format";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	Icon,
} from "../../../shared/ui/index";
import { everyPage } from "../../../app/shell/pages";
import AnswerInput from "./AnswerInput.svelte";
import { AnswerQueue, type SaveStatus } from "./answerQueue";
import { answered, clock, type Question, type Room, timeWarning } from "./exam";
import QuestionMedia from "./QuestionMedia.svelte";

const { sessionId, home }: { sessionId: string; home: string } = $props();

/** Answers the server gives when this attempt cannot go on. */
const FINAL = new Set([
	"CBT_TIME_UP",
	"CBT_ATTEMPT_NOT_OPEN",
	"CBT_SESSION_NOT_OPEN",
	"CBT_ATTEMPT_NOT_FOUND",
]);
const SAVE_TEXT: Record<SaveStatus, string> = {
	saved: "Jawaban tersimpan",
	waiting: "Menyimpan…",
	saving: "Menyimpan…",
	failed: "Belum tersimpan. Dicoba lagi otomatis.",
};
const MAX_QUESTIONS = 1000;

let room = $state<Room | null>(null);
let questions = $state<Question[]>([]);
let answers = $state<Record<string, unknown>>({});
const flagged = new SvelteSet<string>();
const links = new Map<string, { url: string; mime_type: string }>();
let position = $state(0);
let loading = $state(true);
let loadError = $state<string | null>(null);
let saveStatus = $state<SaveStatus>("saved");
let submitError = $state<string | null>(null);
let submitting = $state(false);
let left = $state(0);
let leftPage = $state(false);
let listOpen = $state(false);
let ended = $state<{
	title: string;
	text: string;
	score?: number | null;
} | null>(null);
let heading = $state<HTMLHeadingElement | null>(null);

let queue: AnswerQueue | null = null;
/** Server time minus device time. */
let offset = 0;
let warned = "";
let announcement = $state("");

const question = $derived(questions[position]);
const done = $derived(questions.filter((q) => answered(answers[q.id])).length);
const hurry = $derived(left <= 300_000);
const codeOf = (e: unknown) =>
	e instanceof EdutrenApiError ? e.body.code : "";
const flagKey = $derived(`edutren-exam-flags:${room?.attempt_id ?? ""}`);

function setClock(serverNow: string) {
	offset = new Date(serverNow).getTime() - Date.now();
}

function finish(title: string, text: string, score?: number | null) {
	queue?.stop();
	try {
		localStorage.removeItem(flagKey);
	} catch {
		// Private mode; nothing was kept.
	}
	listOpen = false;
	ended = { title, text, score };
	void tick().then(() => heading?.focus());
}

function closedBy(error: unknown) {
	finish(
		codeOf(error) === "CBT_TIME_UP" ? "Waktu habis" : "Ujian sudah selesai",
		"Jawaban yang tersimpan sudah dikumpulkan. Hasilnya tampil di Ujian saya.",
	);
}

async function readRoom(): Promise<Room> {
	const body = await session.client.apiList<{ data: Room }>(
		`/portal/cbt/sessions/${sessionId}/room`,
	);
	setClock(body.data.now);
	return body.data;
}

async function load() {
	loading = true;
	loadError = null;
	try {
		const entered = await readRoom();
		const { items } = await everyPage<Question>(async (cursor) => {
			const body = await session.client.apiList<{
				data?: Question[];
				meta?: { next_cursor?: string | null };
			}>(
				`/portal/cbt/sessions/${sessionId}/questions`,
				cursor ? `limit=100&cursor=${cursor}` : "limit=100",
			);
			return { items: body.data ?? [], next: body.meta?.next_cursor };
		}, MAX_QUESTIONS);
		queue?.pause();
		queue = new AnswerQueue({
			key: `edutren-exam-answers:${entered.attempt_id}`,
			store: localStorage,
			isFinal: (e) => FINAL.has(codeOf(e)),
			onFinal: (e) =>
				codeOf(e) === "CBT_TIME_UP" ? void handIn(true) : closedBy(e),
			onStatus: (status) => (saveStatus = status),
			send: async (batch) => {
				const reply = await session.client.apiWrite<{
					saved_at: string;
				}>(`/portal/cbt/attempts/${entered.attempt_id}/answers`, {
					method: "PUT",
					body: JSON.stringify({ answers: asList(batch) }),
				});
				setClock(reply.data.saved_at);
			},
		});
		questions = items;
		answers = { ...entered.answers, ...Object.fromEntries(queue.pending) };
		room = entered;
		readFlags();
		tickClock();
		void queue.flush();
	} catch (e) {
		if (FINAL.has(codeOf(e))) closedBy(e);
		else loadError = e instanceof Error ? e.message : "Ujian gagal dimuat.";
	} finally {
		loading = false;
	}
}

const asList = (batch: Record<string, unknown>) =>
	Object.entries(batch).map(([question_id, answer]) => ({
		question_id,
		answer,
	}));

function readFlags() {
	try {
		for (const id of JSON.parse(localStorage.getItem(flagKey) ?? "[]"))
			flagged.add(id);
	} catch {
		// The marks are a help, not part of the exam.
	}
}

function flag(on: boolean) {
	if (!question) return;
	if (on) flagged.add(question.id);
	else flagged.delete(question.id);
	try {
		localStorage.setItem(flagKey, JSON.stringify([...flagged]));
	} catch {
		// See `readFlags`.
	}
}

function answer(value: unknown) {
	if (!question) return;
	answers = { ...answers, [question.id]: value };
	queue?.set(question.id, value);
}

async function go(to: number) {
	position = Math.min(Math.max(to, 0), questions.length - 1);
	listOpen = false;
	await tick();
	window.scrollTo({ top: 0 });
	heading?.focus({ preventScroll: true });
}

async function askToHandIn() {
	const empty = questions.length - done;
	const parts = [
		empty > 0 ? `${empty} soal belum dijawab.` : "Semua soal sudah dijawab.",
		flagged.size > 0 ? `${flagged.size} soal masih ditandai ragu-ragu.` : "",
		"Setelah dikumpulkan, jawaban tidak dapat diubah.",
	];
	const sure = await confirmDialog({
		title: "Kumpulkan ujian?",
		message: parts.filter(Boolean).join(" "),
		confirmLabel: "Kumpulkan",
		cancelLabel: "Periksa lagi",
	});
	if (sure && !ended) await handIn(false);
}

async function handIn(late: boolean) {
	if (submitting || !room || ended) return;
	submitting = true;
	submitError = null;
	try {
		const reply = await session.client.apiWrite<{
			status: string;
			score: number | null;
		}>(`/portal/cbt/attempts/${room.attempt_id}/submit`, {
			method: "POST",
			body: JSON.stringify({
				answers: asList(Object.fromEntries(queue?.pending ?? [])),
			}),
		});
		const graded = reply.data.status === "GRADED";
		finish(
			late ? "Waktu habis, jawaban terkumpul" : "Jawaban terkumpul",
			graded
				? "Ujian ini sudah dinilai."
				: "Nilai keluar setelah guru memeriksa jawaban esai.",
			graded ? reply.data.score : undefined,
		);
	} catch (e) {
		if (FINAL.has(codeOf(e))) closedBy(e);
		else {
			submitError = late
				? "Waktu habis, tetapi jawaban belum terkirim. Dicoba lagi otomatis; jangan tutup halaman ini."
				: `Jawaban belum terkumpul. ${e instanceof Error ? e.message : ""}`.trim();
			if (late) setTimeout(() => void handIn(true), 5000);
		}
	} finally {
		submitting = false;
	}
}

let timeUp = false;
function tickClock() {
	if (!room || ended) return;
	left = new Date(room.deadline_at).getTime() - (Date.now() + offset);
	const warning = timeWarning(left);
	if (warning !== warned) {
		warned = warning;
		announcement = warning;
	}
	if (left <= 0 && !timeUp) {
		timeUp = true;
		void handIn(true);
	}
}

/** The proctor may close the session, and a sleeping device may lose track of the time. */
async function checkRoom() {
	if (!room || ended || submitting) return;
	try {
		await readRoom();
	} catch (e) {
		if (FINAL.has(codeOf(e))) closedBy(e);
	}
}

function visibility() {
	if (!room || ended) return;
	if (document.visibilityState === "hidden") {
		void queue?.flush();
		leftPage = true;
		void session.client
			.apiWrite(`/portal/cbt/attempts/${room.attempt_id}/anti-cheat`, {
				method: "POST",
				body: JSON.stringify({
					event_type: "PINDAH_TAB",
					detail: `Meninggalkan halaman ujian di soal ${position + 1}`,
				}),
			})
			.catch(() => undefined);
	} else void checkRoom();
}

onMount(() => {
	void load();
	const seconds = setInterval(tickClock, 500);
	const minutes = setInterval(() => void checkRoom(), 60_000);
	document.addEventListener("visibilitychange", visibility);
	return () => {
		clearInterval(seconds);
		clearInterval(minutes);
		document.removeEventListener("visibilitychange", visibility);
		if (!ended) void queue?.flush();
		queue?.pause();
	};
});

const numberClass = (q: Question, index: number) =>
	[
		"relative grid size-11 cursor-pointer place-items-center rounded-md border text-sm font-semibold tabular-nums",
		answered(answers[q.id])
			? "border-teal-700 bg-teal-700 text-white"
			: "border-slate-400 bg-white text-slate-800 hover:bg-slate-50",
		index === position
			? "ring-2 ring-teal-700 ring-offset-2 ring-offset-white"
			: "",
	].join(" ");
const numberLabel = (q: Question, index: number) =>
	[
		`Soal ${index + 1}`,
		answered(answers[q.id]) ? "terjawab" : "belum dijawab",
		flagged.has(q.id) ? "ragu-ragu" : "",
	]
		.filter(Boolean)
		.join(", ");
</script>

<svelte:head>
	<title>{room?.title ?? "Ujian"} · Edutren</title>
</svelte:head>

{#snippet numbers()}
	<ol class="flex flex-wrap gap-2.5">
		{#each questions as q, index (q.id)}
			<li>
				<button type="button" class={numberClass(q, index)} aria-label={numberLabel(q, index)} aria-current={index === position ? "step" : undefined} onclick={() => void go(index)}>
					{index + 1}
					{#if flagged.has(q.id)}<span class="absolute -top-1.5 -right-1.5 grid size-5 place-items-center rounded-full bg-amber-300 text-xs font-bold text-amber-950" aria-hidden="true">?</span>{/if}
				</button>
			</li>
		{/each}
	</ol>
	<p class="mt-3 text-sm text-slate-600">Berwarna: sudah dijawab. Tanda tanya: ragu-ragu.</p>
{/snippet}

<div class="min-h-svh bg-slate-50 text-slate-900">
	{#if ended}
		<main class="mx-auto grid min-h-svh max-w-lg content-center px-4 py-10 text-center">
			<h1 bind:this={heading} tabindex="-1" class="text-2xl font-semibold text-slate-900 outline-none">{ended.title}</h1>
			<p class="mt-2 text-slate-700">{ended.text}</p>
			{#if ended.score !== undefined && ended.score !== null}
				<p class="mt-6 text-sm text-slate-600">Nilai Anda</p>
				<p class="text-5xl font-semibold text-slate-900 tabular-nums">{num(ended.score)}</p>
			{/if}
			<div class="mt-8"><Button variant="primary" href="{home}/exams">Kembali ke Ujian saya</Button></div>
		</main>
	{:else if loading}
		<main class="mx-auto max-w-lg px-4 py-16"><LoadingState label="Menyiapkan soal…" /></main>
	{:else if loadError || !room}
		<main class="mx-auto max-w-lg space-y-4 px-4 py-16">
			<ErrorState message={loadError ?? "Ujian gagal dimuat."} onRetry={load} />
			<Button href="{home}/exams">Kembali ke Ujian saya</Button>
		</main>
	{:else}
		<header class="sticky top-0 z-20 border-b border-slate-200 bg-white">
			<div class="mx-auto flex max-w-6xl flex-wrap items-center gap-x-4 gap-y-1 px-4 py-2">
				<p class="min-w-0 flex-1 truncate font-semibold text-slate-900">{room.title}</p>
				<p class="order-last basis-full text-sm lg:order-none lg:basis-auto {saveStatus === 'failed' ? 'font-medium text-rose-700' : 'text-slate-600'}" role="status">{SAVE_TEXT[saveStatus]}</p>
				<p class="flex items-center gap-2 rounded-md border px-3 py-1.5 {hurry ? 'border-rose-300 bg-rose-50 text-rose-800' : 'border-slate-300 bg-white text-slate-900'}">
					<Icon name="clock" size={18} />
					<span class="sr-only">Sisa waktu</span>
					<span role="timer" class="text-lg font-semibold tabular-nums">{clock(left)}</span>
				</p>
				<Button variant="primary" loading={submitting} onclick={() => void askToHandIn()}>Kumpulkan</Button>
			</div>
		</header>
		<p class="sr-only" aria-live="assertive">{announcement}</p>

		<main class="mx-auto grid max-w-6xl gap-5 px-4 py-5 lg:grid-cols-[minmax(0,1fr)_18rem] lg:items-start">
			<div class="min-w-0 space-y-4">
				{#if submitError}<Banner tone="danger">{submitError}</Banner>{/if}
				{#if leftPage}
					<Banner tone="warning" onDismiss={() => (leftPage = false)}>Anda sempat meninggalkan halaman ujian. Kejadian ini tercatat dan terlihat oleh pengawas.</Banner>
				{/if}
				{#if question}
					<article class="rounded-lg border border-slate-200 bg-white p-4 sm:p-6">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<h1 bind:this={heading} tabindex="-1" class="text-base font-semibold text-slate-900 outline-none">Soal {position + 1} dari {questions.length}</h1>
							<label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm font-medium text-slate-800">
								<input type="checkbox" class="size-4 accent-teal-700" checked={flagged.has(question.id)} onchange={(e) => flag(e.currentTarget.checked)} />
								Ragu-ragu
							</label>
						</div>
						<p class="mt-2 mb-5 text-lg leading-relaxed break-words whitespace-pre-line text-slate-900">{question.prompt}</p>
						{#if question.media_key}
							<div class="mb-5"><QuestionMedia {sessionId} questionId={question.id} number={position + 1} {links} /></div>
						{/if}
						{#key question.id}
							<AnswerInput {question} number={position + 1} value={answers[question.id]} disabled={left <= 0} onChange={answer} />
						{/key}
					</article>
					<div class="grid grid-cols-2 gap-2 lg:flex lg:justify-between">
						<Button disabled={position === 0} onclick={() => void go(position - 1)}>Soal sebelumnya</Button>
						<div class="order-last col-span-2 lg:hidden"><Button full icon="grid" onclick={() => (listOpen = true)}>{done}/{questions.length} terjawab</Button></div>
						{#if position < questions.length - 1}
							<Button variant="primary" onclick={() => void go(position + 1)}>Soal berikutnya</Button>
						{:else}
							<Button variant="primary" loading={submitting} onclick={() => void askToHandIn()}>Kumpulkan ujian</Button>
						{/if}
					</div>
				{:else}
					<Banner tone="warning" title="Ujian ini belum punya soal">Beri tahu pengawas agar guru menambahkan soalnya.</Banner>
				{/if}
				<p class="text-sm text-slate-600"><a class="inline-flex min-h-11 items-center underline underline-offset-4 hover:text-slate-900" href="{home}/exams">Kembali ke Ujian saya</a>, jawaban tetap tersimpan tetapi waktu terus berjalan.</p>
			</div>
			<aside class="sticky top-20 hidden rounded-lg border border-slate-200 bg-white p-4 lg:block" aria-label="Daftar soal">
				<h2 class="mb-3 text-sm font-semibold text-slate-900">{done} dari {questions.length} terjawab</h2>
				{@render numbers()}
			</aside>
		</main>
		{#if listOpen}
			<Dialog open title="{done} dari {questions.length} terjawab" onClose={() => (listOpen = false)}>{@render numbers()}</Dialog>
		{/if}
	{/if}
</div>
