<script lang="ts">
	// Tahfidz santri (dipakai ulang portal wali): juz lulus ujian & syahadah, juz berjalan, riwayat setoran
	// ziyadah/muraja'ah/tasmi', catatan muhaffizh, dan jadwal ujian berikutnya.
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	interface Props {
		studentId?: string;
		home?: string;
	}

	const { studentId = db.persona.studentId, home = "/demo/student" }: Props = $props();
	const query = createQuery(() => {
		const logs = db.where("edu_tahfidz_logs", (l) => l.student_id === studentId).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)));
		const exams = db.where("pst_tahfidz_exams", (e) => e.student_id === studentId).sort((a, b) => String(b.exam_on).localeCompare(String(a.exam_on)));
		const member = db.first("pst_halaqah_members", (m) => m.student_id === studentId);
		return { logs, exams, halaqah: db.get("pst_halaqahs", member?.halaqah_id) };
	}, { isEmpty: (d) => d.logs.length === 0 && d.exams.length === 0 });
</script>

<PageHeader title="Tahfidz" description="Progres hafalan Al-Qur'an, setoran harian, dan ujian per juz." icon="book" crumbs={[{ label: "Beranda", href: home }, { label: "Tahfidz" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada setoran" emptyDescription="Setoran hafalan akan tampil setelah dicatat muhaffizh.">
	{#snippet children(d)}
		{@const passed = d.exams.filter((e) => e.status === "PASSED")}
		{@const next = d.exams.find((e) => e.status === "SCHEDULED")}
		{@const target = Number(d.halaqah?.target_juz ?? 3)}
		<div class="mb-4 grid gap-3 sm:grid-cols-3">
			<StatCard label="Juz lulus ujian" value={String(passed.length)} icon="award" tone="success" hint={passed.map((e) => `juz ${String(e.juz)}`).join(", ") || "Belum ada"} />
			<StatCard label="Setoran 30 hari" value={String(d.logs.filter((l) => String(l.recorded_on) >= "2026-11-11").length)} icon="book-open" />
			<StatCard label="Ujian berikutnya" value={next ? `Juz ${String(next.juz)}` : "—"} icon="calendar" hint={next ? dateId(next.exam_on) : "Belum dijadwalkan"} />
		</div>
		<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4">
			<p class="text-sm">{d.halaqah?.name ?? "Halaqah"} · muhaffizh {db.get("mod_employees", d.halaqah?.mentor_employee_id)?.full_name ?? "—"} · {d.halaqah?.schedule_note ?? ""}</p>
			<div class="mt-2"><Progress value={passed.length} max={Math.max(1, target)} label="Target {target} juz tahun ini" showValue /></div>
		</section>
		{#if passed.some((e) => e.certificate_number)}<div class="mb-4"><Banner tone="success" title="Syahadah tahfidz">{passed.filter((e) => e.certificate_number).map((e) => `Juz ${String(e.juz)} (${enumLabel(e.predicate)}) · ${String(e.certificate_number)}`).join(" · ")}</Banner></div>{/if}
		<div class="grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Riwayat setoran</h2>
				<ol class="mt-2 divide-y divide-slate-100">
					{#each d.logs.slice(0, 14) as l (l.id)}<li class="flex flex-wrap items-center gap-2 py-2 text-sm"><span class="w-24 text-slate-600">{dateId(l.recorded_on)}</span><span class="min-w-0 flex-1"><span class="font-medium">{l.surah} {l.ayah_from}–{l.ayah_to}</span><span class="block text-xs text-slate-500">{enumLabel(l.kind)}{l.juz ? ` · juz ${String(l.juz)}` : ""}{l.note ? ` · ${String(l.note)}` : ""}</span></span><span class="grid size-8 place-items-center rounded-full text-sm font-bold {l.grade === 'A' ? 'bg-emerald-100 text-emerald-800' : l.grade === 'B' ? 'bg-sky-100 text-sky-800' : l.grade === 'C' ? 'bg-amber-100 text-amber-900' : 'bg-rose-100 text-rose-800'}">{l.grade}</span></li>{/each}
				</ol>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Ujian per juz</h2>
				<ul class="mt-2 divide-y divide-slate-100">
					{#each d.exams as e (e.id)}<li class="flex flex-wrap items-center gap-2 py-2 text-sm"><span class="min-w-0 flex-1"><span class="font-medium">Juz {e.juz}</span><span class="block text-xs text-slate-500">{dateId(e.exam_on)}{e.final_score ? ` · nilai ${String(e.final_score)} (kelancaran ${String(e.fluency_score)}, tajwid ${String(e.tajwid_score)}, fashahah ${String(e.fashahah_score)})` : ""}</span></span>{#if e.predicate}<StatusBadge value={e.predicate} />{/if}<StatusBadge value={e.status} /></li>{:else}<li class="py-2 text-sm text-slate-500">Belum ada ujian.</li>{/each}
				</ul>
			</section>
		</div>
	{/snippet}
</QueryView>
