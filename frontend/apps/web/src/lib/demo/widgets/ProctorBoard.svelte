<script lang="ts">
	// Pengawasan sesi CBT: token, sisa waktu, status tiap peserta, kejadian anti-curang, aksi pengawas.
	import { dateTimeId, timeId } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		session: Row;
		area?: "admin" | "guru";
	}

	const { session, area = "admin" }: Props = $props();
	const exam = $derived(db.get("cbt_exams", session.exam_id));
	const total = $derived(db.count("cbt_questions", (q) => q.bank_id === exam?.bank_id));
	const students = $derived(db.where("mod_students", (s) => s.study_group_id === session.study_group_id && s.status === "ACTIVE"));
	const attemptOf = (s: Row) => db.first("cbt_student_attempts", (a) => a.session_id === session.id && a.student_id === s.id);
	const events = $derived(db.where("cbt_anti_cheat_events", (e) => db.get("cbt_student_attempts", e.attempt_id)?.session_id === session.id));
	const counts = $derived({
		none: students.filter((s) => !attemptOf(s)).length,
		progress: students.filter((s) => attemptOf(s)?.status === "IN_PROGRESS").length,
		done: students.filter((s) => ["SUBMITTED", "GRADED"].includes(String(attemptOf(s)?.status))).length,
	});
	const canAct = $derived(session.status === "OPEN" && demo.can("ACADEMIC_WRITE", area));

	async function forceSubmit(a: Row) {
		await perform(() => db.update("cbt_student_attempts", a.id, { status: "SUBMITTED", submitted_at: new Date().toISOString() }), { success: "Jawaban peserta dikirim paksa." });
	}
	async function resetLogin(s: Row) {
		await perform(() => db.insert("core_audit_logs", { user_id: db.persona.teacherUserId, module_code: "cbt", action: "CBT_LOGIN_RESET", entity: "mod_students", entity_id: s.id, detail: `Reset login ${String(s.full_name)}`, ip_address: "10.10.1.20" }), { success: `${String(s.full_name)} dapat masuk ulang dengan token.` });
	}
</script>

<div class="space-y-4">
	<div class="grid gap-3 sm:grid-cols-4">
		<div class="rounded-lg border border-slate-200 bg-white p-3"><p class="text-xs text-slate-500">Token</p><p class="font-mono text-2xl font-semibold tracking-widest">{exam?.token}</p></div>
		<div class="rounded-lg border border-slate-200 bg-white p-3"><p class="text-xs text-slate-500">Belum mulai</p><p class="text-2xl font-semibold">{counts.none}</p></div>
		<div class="rounded-lg border border-sky-200 bg-sky-50 p-3"><p class="text-xs text-sky-800">Mengerjakan</p><p class="text-2xl font-semibold text-sky-900">{counts.progress}</p></div>
		<div class="rounded-lg border border-emerald-200 bg-emerald-50 p-3"><p class="text-xs text-emerald-800">Selesai</p><p class="text-2xl font-semibold text-emerald-900">{counts.done}</p></div>
	</div>
	{#if session.status === "SCHEDULED"}<Banner tone="info">Sesi belum dibuka. Buka sesi pada jam {timeId(exam?.starts_at)} lalu bacakan token.</Banner>{:else if session.status === "CLOSED"}<Banner tone="neutral">Sesi ditutup; percobaan berlangsung sudah dikirim otomatis.</Banner>{/if}
	{#if events.length}<Banner tone="warning" title="{events.length} kejadian anti-curang">Peserta keluar layar penuh/berpindah tab; detail ada di kolom kanan.</Banner>{/if}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="w-full min-w-[680px] text-sm">
			<caption class="sr-only">Peserta sesi</caption>
			<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Peserta</th><th class="px-3 py-2">Status</th><th class="px-3 py-2">Progres</th><th class="px-3 py-2">Nilai</th><th class="px-3 py-2">Anti-curang</th><th class="px-3 py-2"><span class="sr-only">Aksi</span></th></tr></thead>
			<tbody>
				{#each students as s (s.id)}
					{@const a = attemptOf(s)}
					{@const answered = a ? db.count("cbt_attempt_answers", (x) => x.attempt_id === a.id) : 0}
					{@const ev = a ? events.filter((e) => e.attempt_id === a.id) : []}
					<tr class="border-t border-slate-100">
						<td class="px-3 py-2 font-medium">{s.full_name}</td>
						<td class="px-3 py-2">{#if a}<StatusBadge value={a.status} />{:else}<StatusBadge value="PLANNED" label="Belum mulai" />{/if}</td>
						<td class="px-3 py-2"><div class="flex items-center gap-2"><div class="h-2 w-24 overflow-hidden rounded bg-slate-100"><div class="h-full bg-teal-600" style="width: {total ? (answered / total) * 100 : 0}%"></div></div><span class="text-xs tabular-nums text-slate-600">{answered}/{total}</span></div></td>
						<td class="px-3 py-2 tabular-nums">{a?.score ?? "—"}</td>
						<td class="px-3 py-2 text-xs {ev.length ? 'text-amber-800' : 'text-slate-400'}">{ev.length ? ev.map((e) => e.detail).join("; ") : "—"}</td>
						<td class="px-3 py-2 text-right whitespace-nowrap">
							{#if canAct && a?.status === "IN_PROGRESS"}<Button size="sm" variant="subtle" onclick={() => forceSubmit(a)}>Kirim paksa</Button>{/if}
							{#if canAct}<Button size="sm" variant="ghost" onclick={() => resetLogin(s)}>Reset login</Button>{/if}
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	<p class="text-xs text-slate-500">Waktu ujian {dateTimeId(exam?.starts_at)} – {timeId(exam?.ends_at)} · durasi {exam?.duration_minutes} menit · mode {exam?.mode === "LAN_SYNC" ? "LAN (luring, sinkron)" : "daring"}.</p>
</div>
