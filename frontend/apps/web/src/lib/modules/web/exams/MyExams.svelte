<script lang="ts">
// The exams of a student's classes: start with the token from the proctor, continue, or see the
// result.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import {
	dateTimeShortId,
	dayDateId,
	num,
	timeId,
} from "../../../shared/core/format";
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
} from "../../../shared/ui/index";
import { groupExams, type MyExam } from "./exam";
import { startExam } from "./startExam";

const { home }: { home: string } = $props();

let exams = $state<MyExam[]>([]);
let loading = $state(true);
let error = $state<string | null>(null);
let starting = $state<MyExam | null>(null);
let token = $state("");
let tokenError = $state<string | null>(null);
let busy = $state(false);

const groups = $derived(groupExams(exams));

async function load() {
	loading = exams.length === 0;
	error = null;
	try {
		const body = await session.client.apiList<{ data?: MyExam[] }>(
			"/portal/cbt/exams",
		);
		exams = body.data ?? [];
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar ujian gagal dimuat.";
	} finally {
		loading = false;
	}
}

const roomOf = (exam: MyExam) => `${home}/exams/${exam.session_id}`;

function openToken(exam: MyExam) {
	starting = exam;
	token = "";
	tokenError = null;
}

async function start(event: SubmitEvent) {
	event.preventDefault();
	const exam = starting;
	if (!exam || busy) return;
	if (exam.needs_token && !token.trim()) {
		tokenError = "Isi token yang dibacakan pengawas.";
		return;
	}
	busy = true;
	tokenError = null;
	try {
		await startExam(home, exam.session_id, token.trim() || null);
	} catch (e) {
		tokenError = e instanceof Error ? e.message : "Ujian belum bisa dimulai.";
	} finally {
		busy = false;
	}
}

const facts = (exam: MyExam) =>
	[
		exam.subject,
		`${exam.question_count} soal`,
		`${exam.duration_minutes} menit`,
		exam.room && `Ruang ${exam.room}`,
	]
		.filter(Boolean)
		.join(" · ");

function when(exam: MyExam): string {
	if (exam.state === "WAITING_GRADE" || exam.state === "GRADED")
		return `Dikumpulkan ${dateTimeShortId(exam.submitted_at)}`;
	const day = dayDateId(exam.starts_at);
	const lastDay = dayDateId(exam.ends_at);
	return `${day}, ${timeId(exam.starts_at)} sampai ${lastDay === day ? "" : `${lastDay}, `}${timeId(exam.ends_at)}`;
}

onMount(() => void load());
</script>

<svelte:head>
	<title>Ujian saya · Edutren</title>
</svelte:head>

<div class="space-y-5">
	<PageHeader title="Ujian saya" description="Jadwal ujian kelas Anda beserta hasilnya." crumbs={[{ label: "Beranda", href: home }, { label: "Ujian saya" }]}>
		{#snippet actions()}
			<Button icon="refresh" onclick={() => void load()}>Muat ulang</Button>
		{/snippet}
	</PageHeader>

	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat ujian…" />
	{:else if exams.length === 0}
		<EmptyState icon="clipboard" title="Belum ada ujian" description="Ujian tampil di sini setelah guru menjadwalkannya untuk kelas Anda." />
	{:else}
		{#each groups as group (group.title)}
			<section aria-label={group.title}>
				<h2 class="mb-2 text-sm font-semibold text-slate-900">{group.title}</h2>
				<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
					{#each group.exams as exam (exam.session_id)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<div class="min-w-0 flex-1 basis-60">
								<p class="font-medium break-words text-slate-900">{exam.title}</p>
								<p class="text-sm text-slate-600">{facts(exam)}</p>
								<p class="text-sm text-slate-700">{when(exam)}</p>
							</div>
							{#if exam.state === "READY"}
								<Button variant="primary" label="Mulai ujian {exam.title}" onclick={() => openToken(exam)}>Mulai ujian</Button>
							{:else if exam.state === "RUNNING"}
								<Button variant="primary" href={roomOf(exam)} label="Lanjutkan ujian {exam.title}">Lanjutkan ujian</Button>
							{:else if exam.state === "WAITING_OPEN"}
								<p class="text-sm font-medium text-slate-700">Menunggu pengawas membuka sesi</p>
							{:else if exam.state === "GRADED"}
								<p class="text-sm text-slate-700">Nilai <span class="ml-1 text-lg font-semibold text-slate-900 tabular-nums">{num(exam.score)}</span></p>
							{:else if exam.state === "WAITING_GRADE"}
								<p class="text-sm font-medium text-slate-700">Menunggu nilai dari guru</p>
							{:else if exam.state === "MISSED"}
								<p class="text-sm font-medium text-slate-700">Tidak diikuti</p>
							{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	{/if}
</div>

{#if starting}
	{@const exam = starting}
	<Dialog open title="Mulai {exam.title}" onClose={() => { if (!busy) starting = null; }}>
		<form id="exam-token-form" class="space-y-4" onsubmit={start} novalidate>
			<Banner tone="warning">Waktu {exam.duration_minutes} menit berjalan sejak Anda menekan Mulai dan tidak dapat dihentikan. Pindah tab atau aplikasi selama ujian tercatat dan terlihat oleh pengawas.</Banner>
			{#if exam.needs_token}<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Token ujian</span>
				<input class="{controlClass} font-mono tracking-widest uppercase" data-autofocus autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="12" bind:value={token} aria-invalid={tokenError ? "true" : undefined} aria-describedby="exam-token-note" />
				<span id="exam-token-note" class="mt-1 block text-sm {tokenError ? 'text-rose-700' : 'text-slate-600'}" role={tokenError ? "alert" : undefined}>{tokenError ?? "Dibacakan pengawas di ruang ujian."}</span>
			</label>{:else if tokenError}<Banner tone="danger">{tokenError}</Banner>{/if}
		</form>
		{#snippet footer()}
			<Button disabled={busy} onclick={() => (starting = null)}>Batal</Button>
			<Button variant="primary" loading={busy} onclick={() => (document.getElementById("exam-token-form") as HTMLFormElement | null)?.requestSubmit()}>Mulai</Button>
		{/snippet}
	</Dialog>
{/if}
