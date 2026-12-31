<script lang="ts">
// One online class of a student: notices, lessons, tasks with handing in, and quizzes. A guardian
// reads the same page of their child without the buttons.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeShortId, dayDateId, num } from "../../../shared/core/format";
import { Banner, Button, EmptyState, Icon, PageHeader } from "../../../shared/ui/index";
import { startExam } from "../exams/startExam";
import { type ClassroomData, type Quiz, quizState, type Task, taskState, webLink } from "./classroom";
import HandInDialog from "./HandInDialog.svelte";

const { courseId, home }: { courseId: string; home: string } = $props();

let room = $state<ClassroomData | null>(null);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let problem = $state<string | null>(null);
let handing = $state.raw<Task | null>(null);
let starting = $state<string | null>(null);
const now = Date.now();

async function load() {
	error = null;
	try {
		room = await session.client.api<ClassroomData>(
			`/portal/elearning/courses/${encodeURIComponent(courseId)}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Kelas gagal dimuat.";
	}
}

/** The quiz starts here; it needs no token because no proctor reads one out. */
async function openQuiz(quiz: Quiz) {
	starting = quiz.id;
	problem = null;
	try {
		await startExam(home, quiz.session_id, null, quiz.status === "IN_PROGRESS");
	} catch (e) {
		problem = e instanceof Error ? e.message : "Kuis belum bisa dibuka.";
	} finally {
		starting = null;
	}
}

async function openFile(task: Task) {
	problem = null;
	try {
		const id = String(task.file_key).replace(/^file:/, "");
		const { data: link } = await session.client.apiWrite<{ url: string }>(
			`/portal/elearning/files/${encodeURIComponent(id)}/link`,
			{ method: "POST" },
		);
		const anchor = document.createElement("a");
		anchor.href = link.url;
		anchor.download = "";
		anchor.click();
	} catch (e) {
		problem = e instanceof Error ? e.message : "Berkas gagal dibuka.";
	}
}

onMount(() => void load());

const card = "rounded-lg border border-slate-200 bg-white";
</script>

<svelte:head>
	<title>{room?.title ?? "Kelas daring"} · Edutren</title>
</svelte:head>

<div class="space-y-6">
	<PageHeader
		title={room?.title ?? "Kelas daring"}
		description={room ? [room.subject, room.own ? null : room.student_name].filter(Boolean).join(" · ") : undefined}
		crumbs={[{ label: "Beranda", href: home }, { label: "Kelas daring", href: `${home}/classes` }, { label: room?.title ?? "Kelas" }]}
	/>
	{#if notice}<Banner tone="success">{notice}</Banner>{/if}
	{#if problem}<Banner tone="danger">{problem}</Banner>{/if}

	{#if error}
		<ErrorState message={error} onRetry={() => void load()} />
	{:else if !room}
		<LoadingState label="Memuat kelas…" />
	{:else}
		{#if room.description}<p class="max-w-prose text-sm whitespace-pre-line text-slate-700">{room.description}</p>{/if}
		{#if !room.notices.length && !room.lessons.length && !room.tasks.length && !room.quizzes.length}
			<EmptyState icon="monitor" title="Kelas ini masih kosong" description="Materi, tugas, dan kuis tampil di sini setelah guru menambahkannya." />
		{/if}

		{#if room.notices.length}
			<section aria-label="Pengumuman" class="space-y-2">
				<h2 class="text-sm font-semibold text-slate-900">Pengumuman</h2>
				<ul class="divide-y divide-slate-200 {card}">
					{#each room.notices as one (one.id)}
						<li class="px-4 py-3">
							<p class="font-medium text-slate-900">{one.title}</p>
							<p class="mt-0.5 text-sm whitespace-pre-line text-slate-700">{one.body}</p>
							<p class="mt-1 text-xs text-slate-600">{dayDateId(one.created_at)}</p>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if room.tasks.length}
			<section aria-label="Tugas" class="space-y-2">
				<h2 class="text-sm font-semibold text-slate-900">Tugas</h2>
				<ul class="divide-y divide-slate-200 {card}">
					{#each room.tasks as task (task.id)}
						{@const state = taskState(task, now)}
						<li class="space-y-2 px-4 py-3">
							<div class="flex flex-wrap items-start justify-between gap-3">
								<div class="min-w-0 flex-1 basis-60">
									<p class="font-medium break-words text-slate-900">{task.title}</p>
									{#if task.due_at}<p class="text-sm text-slate-600">Batas {dateTimeShortId(task.due_at)}</p>{/if}
									<p class="text-sm {state.late && !task.submitted_at ? 'font-medium text-rose-700' : 'text-slate-700'}">{state.text}</p>
								</div>
								{#if task.score !== null}
									<p class="text-sm text-slate-700">Nilai <span class="ml-1 text-lg font-semibold text-slate-900 tabular-nums">{num(task.score)}</span> dari {task.max_score}</p>
								{:else if room.own && state.open}
									<Button variant={task.submitted_at ? "secondary" : "primary"} label="{task.submitted_at ? 'Ubah jawaban' : 'Kumpulkan'} {task.title}" onclick={() => (handing = task)}>{task.submitted_at ? "Ubah jawaban" : "Kumpulkan"}</Button>
								{/if}
							</div>
							{#if task.instructions}<p class="max-w-prose text-sm whitespace-pre-line text-slate-700">{task.instructions}</p>{/if}
							{#if task.answer_text || task.file_key}
								<div class="rounded-md bg-slate-50 px-3 py-2 text-sm text-slate-700">
									<p class="text-xs font-medium text-slate-600">Jawaban yang dikumpulkan</p>
									{#if task.answer_text}<p class="mt-1 whitespace-pre-line">{task.answer_text}</p>{/if}
									{#if task.file_key}
										{#if room.own}
											<div class="mt-1"><Button size="sm" icon="download" onclick={() => void openFile(task)}>Buka berkas</Button></div>
										{:else}
											<p class="mt-1">Satu berkas terlampir.</p>
										{/if}
									{/if}
								</div>
							{/if}
							{#if task.feedback}<p class="text-sm text-slate-700"><span class="font-medium text-slate-900">Catatan guru:</span> {task.feedback}</p>{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		{#if room.quizzes.length}
			<section aria-label="Kuis" class="space-y-2">
				<h2 class="text-sm font-semibold text-slate-900">Kuis</h2>
				<ul class="divide-y divide-slate-200 {card}">
					{#each room.quizzes as quiz (quiz.id)}
						{@const state = quizState(quiz, now)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
							<div class="min-w-0 flex-1 basis-60">
								<p class="font-medium break-words text-slate-900">{quiz.title}</p>
								<p class="text-sm text-slate-600">{[quiz.quiz_type === "REMEDIAL" && "Remedial", `${quiz.question_count} soal`, quiz.duration_minutes && `${quiz.duration_minutes} menit`].filter(Boolean).join(" · ")}</p>
								<p class="text-sm text-slate-700">{state.text}</p>
							</div>
							{#if room.own && state.open}
								<Button variant="primary" loading={starting === quiz.id} label="{quiz.status === 'IN_PROGRESS' ? 'Lanjutkan' : 'Kerjakan'} {quiz.title}" onclick={() => void openQuiz(quiz)}>{quiz.status === "IN_PROGRESS" ? "Lanjutkan" : "Kerjakan"}</Button>
							{/if}
						</li>
					{/each}
				</ul>
				{#if room.own}<p class="text-xs text-slate-600">Waktu kuis berjalan sejak Anda menekan Kerjakan dan tidak dapat dihentikan.</p>{/if}
			</section>
		{/if}

		{#if room.lessons.length}
			<section aria-label="Materi" class="space-y-2">
				<h2 class="text-sm font-semibold text-slate-900">Materi</h2>
				<div class="divide-y divide-slate-200 {card}">
					{#each room.lessons as lesson, i (lesson.id)}
						{@const link = webLink(lesson.content?.tautan)}
						<details class="group px-4 py-3" open={i === room.lessons.length - 1}>
							<summary class="flex min-h-11 cursor-pointer items-center justify-between gap-3 font-medium text-slate-900">
								{lesson.title}
								<Icon name="chevron-down" size={16} class="shrink-0 text-slate-500 transition-transform group-open:rotate-180" />
							</summary>
							<div class="max-w-prose space-y-2 pt-1 pb-2 text-sm text-slate-700">
								{#if lesson.content?.materi}<p class="whitespace-pre-line">{lesson.content.materi}</p>{/if}
								{#if link}
									<a class="inline-flex min-h-11 items-center gap-1.5 font-medium break-all text-teal-800 hover:underline" href={link} target="_blank" rel="noopener noreferrer">{link}</a>
								{:else if lesson.content?.tautan}
									<p>{lesson.content.tautan}</p>
								{/if}
								{#if !lesson.content?.materi && !lesson.content?.tautan}<p class="text-slate-600">Guru belum mengisi materi ini.</p>{/if}
							</div>
						</details>
					{/each}
				</div>
			</section>
		{/if}
	{/if}
</div>

{#if handing}
	<HandInDialog
		task={handing}
		onClose={() => (handing = null)}
		onDone={(message) => {
			handing = null;
			notice = message;
			void load();
		}}
	/>
{/if}
