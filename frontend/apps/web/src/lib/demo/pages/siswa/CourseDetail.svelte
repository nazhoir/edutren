<script lang="ts">
	// Kelas daring siswa: materi, tugas (kumpulkan teks/berkas; terlambat otomatis ditandai), pengumuman.
	import { DEMO_TODAY, dateTimeId, relative } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import { myCourses } from "./ctx";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let tab = $state("tugas");
	let openId = $state<string | null>(null);
	let answer = $state("");
	let file = $state<string | null>(null);
	let error = $state("");
	const query = createQuery(() => {
		const c = db.get("lms_courses", id);
		if (!c) throw new ApiError(404, "NOT_FOUND", "Kelas tidak ditemukan.");
		if (!myCourses().some((x) => x.id === id)) throw new ApiError(403, "PERMISSION_DENIED", "Anda tidak terdaftar di kelas ini.");
		return c;
	});
	const items = $derived(db.where("lms_assignments", (a) => a.course_id === id).map((a) => ({ a, s: db.first("lms_submissions", (s) => s.assignment_id === a.id && s.student_id === db.persona.studentId) })));

	async function submit(a: Row, s: Row | undefined) {
		error = "";
		if (!answer.trim() && !file) return (error = "Isi jawaban atau unggah berkas.");
		const late = String(a.due_at) < DEMO_TODAY.toISOString();
		const res = await perform(() => {
			const values = { submitted_at: new Date().toISOString(), answer_text: answer || null, file_key: file, status: late ? "LATE" : "SUBMITTED", score: null };
			return s ? db.update("lms_submissions", s.id, values) : db.insert("lms_submissions", { assignment_id: a.id, student_id: db.persona.studentId, ...values });
		}, { success: late ? "Terkirim (terlambat); guru tetap dapat menilai." : "Tugas terkirim." });
		if (res.ok) {
			openId = null;
			answer = "";
			file = null;
		}
	}
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(course)}
		<PageHeader title={String(course.subject)} description={String(course.description ?? "")} icon="monitor" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Kelas", href: "/demo/student/kelas" }, { label: String(course.subject) }]} />
		{#if course.status === "ARCHIVED"}<div class="mb-3"><Banner tone="neutral">Kelas diarsipkan; materi dapat dibaca tetapi tugas tidak dapat dikumpulkan.</Banner></div>{/if}
		<Tabs tabs={[{ key: "tugas", label: "Tugas", count: items.length }, { key: "materi", label: "Materi" }, { key: "pengumuman", label: "Pengumuman" }]} active={tab} onChange={(k) => (tab = k)} />
		{#if tab === "tugas"}
			<ul class="space-y-3">
				{#each items as { a, s } (a.id)}
					{@const overdue = String(a.due_at) < DEMO_TODAY.toISOString()}
					<li class="rounded-lg border border-slate-200 bg-white p-4">
						<div class="flex flex-wrap items-start justify-between gap-2">
							<div><p class="font-semibold">{a.title}</p><p class="text-xs {overdue && (!s || s.status === 'ASSIGNED') ? 'text-rose-700' : 'text-slate-500'}">Tenggat {dateTimeId(a.due_at)} ({relative(a.due_at)})</p></div>
							<StatusBadge value={s?.status ?? "ASSIGNED"} label={!s || s.status === "ASSIGNED" ? (overdue ? "Belum dikumpulkan · terlambat" : "Belum dikumpulkan") : undefined} />
						</div>
						<p class="mt-2 text-sm text-slate-700">{a.instructions}</p>
						{#if s?.status === "GRADED"}
							<div class="mt-3 rounded-md bg-emerald-50 p-3 text-sm"><p class="font-semibold text-emerald-900">Nilai {s.score}/{a.max_score}</p>{#if s.feedback}<p class="text-emerald-900">“{s.feedback}”</p>{/if}</div>
						{:else if s && (s.status === "SUBMITTED" || s.status === "LATE")}
							<p class="mt-3 text-sm text-slate-600">Dikirim {relative(s.submitted_at)} · menunggu penilaian.</p>
						{:else if course.status !== "ARCHIVED"}
							{#if s?.feedback}<div class="mt-2"><Banner tone="warning" title="Dikembalikan untuk revisi">{s.feedback}</Banner></div>{/if}
							{#if openId === a.id}
								<div class="mt-3 space-y-2">
									<textarea bind:value={answer} rows="4" class="w-full rounded-md border border-slate-300 px-3 py-2 text-sm" placeholder="Tulis jawaban…" aria-label="Jawaban"></textarea>
									<FileInput id="up-{a.id}" value={file} onChange={(v) => (file = v)} accept="image/*,application/pdf" />
									{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
									<div class="flex gap-2"><Button onclick={() => (openId = null)}>Batal</Button><Button variant="primary" icon="send" onclick={() => submit(a, s)}>Kirim</Button></div>
								</div>
							{:else}
								<div class="mt-3"><Button variant="primary" icon="upload" onclick={() => { openId = a.id; error = ""; }}>Kumpulkan</Button></div>
							{/if}
						{/if}
					</li>
				{/each}
			</ul>
		{:else if tab === "materi"}
			<ol class="space-y-2">{#each db.where("lms_lessons", (l) => l.course_id === id).sort((a, b) => Number(a.position) - Number(b.position)) as l (l.id)}<li><details class="rounded-lg border border-slate-200 bg-white p-4"><summary class="cursor-pointer font-medium">{l.title}</summary><p class="mt-2 text-sm text-slate-700">{l.content}</p></details></li>{/each}</ol>
		{:else}
			<ul class="space-y-2">{#each db.where("lms_class_announcements", (a) => a.course_id === id) as a (a.id)}<li class="rounded-lg border border-slate-200 bg-white p-4"><p class="font-medium">{a.title}</p><p class="text-sm text-slate-600">{a.body}</p><p class="text-xs text-slate-500">{relative(a.created_at)}</p></li>{/each}</ul>
		{/if}
	{/snippet}
</QueryView>
