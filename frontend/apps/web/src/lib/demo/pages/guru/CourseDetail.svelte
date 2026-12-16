<script lang="ts">
	import { dateTimeId, relative } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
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
	let assignmentId = $state<string | null>(null);
	let action = $state<RowAction | null>(null);
	let target = $state<Row[]>([]);
	let composing = $state<"lesson" | "assignment" | "announcement" | null>(null);
	let draft = $state<Record<string, string>>({});
	let draftError = $state("");
	const grade = actionsFor("lms_submissions").find((a) => a.key === "grade") ?? null;

	const query = createQuery(() => {
		const course = db.get("lms_courses", id);
		if (!course) throw new ApiError(404, "NOT_FOUND", "Kelas daring tidak ditemukan.");
		if (!myCourses().some((c) => c.id === id)) throw new ApiError(403, "PERMISSION_DENIED", "Kelas ini bukan milik Anda.");
		return course;
	});
	const assignments = $derived(db.where("lms_assignments", (a) => a.course_id === id));
	const submissions = $derived(assignmentId ? db.where("lms_submissions", (s) => s.assignment_id === assignmentId).sort((a, b) => String(a.status).localeCompare(String(b.status))) : []);

	async function publish() {
		draftError = "";
		if (!draft.title?.trim()) return (draftError = "Judul wajib diisi.");
		const kind = composing;
		const res = await perform(() => {
			if (kind === "lesson") return db.insert("lms_lessons", { course_id: id, teaching_module_id: null, title: draft.title, content: draft.body ?? "", position: db.count("lms_lessons", (l) => l.course_id === id) + 1, published_at: new Date().toISOString() });
			if (kind === "assignment") {
				if (!draft.due) throw new Error("DUE_REQUIRED|Tenggat wajib diisi.");
				const a = db.insert("lms_assignments", { course_id: id, title: draft.title, instructions: draft.body ?? "", due_at: new Date(`${draft.due}:00+07:00`).toISOString(), max_score: 100 });
				for (const e of db.where("lms_enrollments", (x) => x.course_id === id)) db.insert("lms_submissions", { assignment_id: a.id, student_id: e.student_id, status: "ASSIGNED" });
				return a;
			}
			return db.insert("lms_class_announcements", { course_id: id, title: draft.title, body: draft.body ?? "" });
		}, { success: kind === "assignment" ? "Tugas dibagikan ke semua peserta." : "Diterbitkan ke kelas." });
		if (res.ok) {
			composing = null;
			draft = {};
		}
	}
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(course)}
		<PageHeader title={String(course.title)} description="{refLabel('edu_study_groups', course.study_group_id)} · {db.count('lms_enrollments', (e) => e.course_id === id)} peserta" icon="monitor" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Kelas daring", href: "/demo/teacher/lms" }, { label: String(course.title) }]}>
			{#snippet meta()}<StatusBadge value={course.status} />{/snippet}
			{#snippet actions()}
				<Button icon="plus" onclick={() => { composing = "lesson"; draft = {}; }}>Materi</Button>
				<Button variant="primary" icon="plus" onclick={() => { composing = "assignment"; draft = {}; }}>Tugas</Button>
			{/snippet}
		</PageHeader>
		<Tabs tabs={[{ key: "tugas", label: "Tugas", count: assignments.length }, { key: "materi", label: "Materi" }, { key: "pengumuman", label: "Pengumuman" }, { key: "peserta", label: "Peserta" }]} active={tab} onChange={(k) => (tab = k)} />
		{#if tab === "tugas"}
			<div class="grid gap-4 lg:grid-cols-[20rem_1fr]">
				<ul class="space-y-2">
					{#each assignments as a (a.id)}
						{@const subs = db.where("lms_submissions", (s) => s.assignment_id === a.id)}
						<li><button type="button" class="w-full rounded-lg border p-3 text-left {assignmentId === a.id ? 'border-teal-500 bg-teal-50' : 'border-slate-200 bg-white'}" aria-pressed={assignmentId === a.id} onclick={() => (assignmentId = a.id)}><span class="block font-medium">{a.title}</span><span class="text-xs text-slate-600">Tenggat {dateTimeId(a.due_at)} · {subs.filter((s) => s.status !== "ASSIGNED").length}/{subs.length} mengumpulkan · {subs.filter((s) => s.status === "SUBMITTED" || s.status === "LATE").length} perlu dinilai</span></button></li>
					{:else}<li><EmptyState compact icon="clipboard" title="Belum ada tugas" description="Buat tugas pertama untuk kelas ini." /></li>{/each}
				</ul>
				<section class="rounded-lg border border-slate-200 bg-white">
					{#if !assignmentId}
						<p class="p-6 text-sm text-slate-600">Pilih tugas untuk melihat pengumpulan siswa.</p>
					{:else}
						<ul class="divide-y divide-slate-100">
							{#each submissions as s (s.id)}
								<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
									<span class="min-w-0 flex-1"><span class="block font-medium">{refLabel("mod_students", s.student_id)}</span><span class="text-xs text-slate-500">{s.submitted_at ? `Dikumpulkan ${relative(s.submitted_at)}` : "Belum mengumpulkan"}{s.file_key ? " · 1 berkas" : ""}</span></span>
									{#if s.score !== null && s.score !== undefined}<span class="font-semibold tabular-nums">{s.score}</span>{/if}
									<StatusBadge value={s.status} />
									{#if grade && (s.status === "SUBMITTED" || s.status === "LATE")}<Button size="sm" variant="primary" onclick={() => { target = [s]; action = grade; }}>Nilai</Button>{/if}
								</li>
							{/each}
						</ul>
					{/if}
				</section>
			</div>
		{:else if tab === "materi"}
			<ol class="space-y-2">{#each db.where("lms_lessons", (l) => l.course_id === id).sort((a, b) => Number(a.position) - Number(b.position)) as l (l.id)}<li class="rounded-lg border border-slate-200 bg-white p-3"><p class="font-medium">{l.title}</p><p class="line-clamp-2 text-sm text-slate-600">{l.content}</p><p class="text-xs text-slate-500">Terbit {relative(l.published_at)}{l.teaching_module_id ? " · dari modul ajar" : ""}</p></li>{/each}</ol>
		{:else if tab === "pengumuman"}
			<div class="mb-3 flex justify-end"><Button icon="megaphone" onclick={() => { composing = "announcement"; draft = {}; }}>Buat pengumuman</Button></div>
			<ul class="space-y-2">{#each db.where("lms_class_announcements", (a) => a.course_id === id) as a (a.id)}<li class="rounded-lg border border-slate-200 bg-white p-3"><p class="font-medium">{a.title}</p><p class="text-sm text-slate-600">{a.body}</p><p class="text-xs text-slate-500">{relative(a.created_at)}</p></li>{/each}</ul>
		{:else}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">{#each db.where("lms_enrollments", (e) => e.course_id === id) as e (e.id)}<li class="px-4 py-2 text-sm">{refLabel("mod_students", e.student_id)}</li>{/each}</ul>
		{/if}
		<ActionDialog table="lms_submissions" rows={target} {action} onClose={() => (action = null)} />
		<Dialog open={!!composing} title={composing === "lesson" ? "Materi baru" : composing === "assignment" ? "Tugas baru" : "Pengumuman baru"} onClose={() => (composing = null)}>
			<div class="space-y-3">
				<label class="block text-sm"><span class="mb-1 block font-medium">Judul *</span><input class="min-h-11 w-full rounded-md border px-3 {draftError ? 'border-rose-400' : 'border-slate-300'}" value={draft.title ?? ""} oninput={(e) => (draft = { ...draft, title: (e.currentTarget as HTMLInputElement).value })} /></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">{composing === "assignment" ? "Petunjuk" : "Isi"}</span><textarea rows="5" class="w-full rounded-md border border-slate-300 px-3 py-2" value={draft.body ?? ""} oninput={(e) => (draft = { ...draft, body: (e.currentTarget as HTMLTextAreaElement).value })}></textarea></label>
				{#if composing === "assignment"}<label class="block text-sm"><span class="mb-1 block font-medium">Tenggat *</span><input type="datetime-local" class="min-h-11 rounded-md border border-slate-300 px-3" value={draft.due ?? ""} oninput={(e) => (draft = { ...draft, due: (e.currentTarget as HTMLInputElement).value })} /></label>{/if}
				{#if draftError}<p class="text-sm text-rose-700" role="alert">{draftError}</p>{/if}
			</div>
			{#snippet footer()}<Button onclick={() => (composing = null)}>Batal</Button><Button variant="primary" icon="send" onclick={publish}>Terbitkan</Button>{/snippet}
		</Dialog>
	{/snippet}
</QueryView>
