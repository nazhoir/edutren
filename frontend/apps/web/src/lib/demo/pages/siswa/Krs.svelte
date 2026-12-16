<script lang="ts">
	// KRS mahasiswa: kelas kuliah semester aktif untuk prodi & semester, batas SKS dari IPS semester lalu,
	// cek prasyarat, ajukan ke dosen PA; status disetujui/ditolak; cuti akademik.
	import { minutesToClock } from "../../core/format";
	import { DAY_NAMES } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { me } from "./ctx";

	let picked = $state<string[] | null>(null);
	let leave = $state(false);
	let leaveReason = $state("");
	const student = $derived(me());
	const krs = $derived(db.first("pt_krs_entries", (k) => k.student_id === student?.id && k.period_id === db.persona.activePeriodId));
	const lastIps = $derived(Number(db.where("pt_student_semesters", (s) => s.student_id === student?.id && s.ips !== null).sort((a, b) => Number(b.semester_no) - Number(a.semester_no))[0]?.ips ?? 3));
	const limit = $derived(lastIps >= 3 ? 24 : lastIps >= 2.5 ? 21 : lastIps >= 2 ? 18 : 15);
	const passedCodes = $derived(new Set(db.where("pt_grades", (g) => g.student_id === student?.id && g.status === "FINAL" && !["D", "E"].includes(String(g.letter))).map((g) => String(db.get("pt_courses", db.get("pt_class_offerings", g.offering_id)?.course_id)?.code))));

	const query = createQuery(() => {
		if (!student?.study_program_id) return [];
		return db.where("pt_class_offerings", (o) => o.period_id === db.persona.activePeriodId && o.status === "OPEN" && db.get("pt_courses", o.course_id)?.study_program_id === student.study_program_id).sort((a, b) => Number(db.get("pt_courses", a.course_id)?.semester) - Number(db.get("pt_courses", b.course_id)?.semester));
	}, { isEmpty: (rows) => rows.length === 0 });

	const chosen = $derived(picked ?? (krs ? db.where("pt_krs_items", (i) => i.krs_id === krs.id && i.status === "ACTIVE").map((i) => String(i.offering_id)) : []));
	const course = (o: Row) => db.get("pt_courses", o.course_id);
	const total = $derived(chosen.reduce((n, id) => n + Number(course(db.get("pt_class_offerings", id) as Row)?.sks ?? 0), 0));
	const editable = $derived(!krs || krs.status === "DRAFT" || krs.status === "REJECTED");

	function blocked(o: Row): string | null {
		const pre = course(o)?.prerequisite_code;
		return pre && !passedCodes.has(String(pre)) ? `Prasyarat ${String(pre)} belum lulus` : null;
	}

	function toggle(id: string) {
		picked = chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id];
	}

	async function submit() {
		await perform(() => {
			let entry = krs;
			if (!entry) entry = db.insert("pt_krs_entries", { scope_type: "INSTITUTION", scope_id: student?.scope_id, student_id: student?.id, study_program_id: student?.study_program_id, period_id: db.persona.activePeriodId, semester: Number(String(student?.grade ?? "").match(/\d+/)?.[0] ?? 1), total_sks: total, status: "SUBMITTED" });
			for (const item of db.where("pt_krs_items", (i) => i.krs_id === entry?.id)) db.remove("pt_krs_items", item.id);
			for (const id of chosen) db.insert("pt_krs_items", { krs_id: entry.id, offering_id: id, status: "ACTIVE" });
			db.update("pt_krs_entries", entry.id, { total_sks: total, status: "SUBMITTED" });
		}, { success: "KRS diajukan ke dosen pembimbing akademik." });
		picked = null;
	}

	async function requestLeave() {
		if (leaveReason.trim().length < 10) return;
		const res = await perform(() => db.insert("pt_academic_leaves", { scope_type: "INSTITUTION", scope_id: student?.scope_id, student_id: student?.id, period_id: db.persona.activePeriodId, reason: leaveReason, status: "SUBMITTED" }), { success: "Pengajuan cuti akademik dikirim ke BAAK." });
		if (res.ok) leave = false;
	}
</script>

<PageHeader title="Kartu Rencana Studi" description="Semester ganjil 2026/2027 · batas SKS {limit} (IPS lalu {lastIps.toFixed(2)})" icon="clipboard-check" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "KRS" }]}>
	{#snippet actions()}<Button variant="ghost" icon="calendar-off" onclick={() => (leave = true)}>Ajukan cuti akademik</Button>{/snippet}
</PageHeader>

{#if krs?.status === "REJECTED"}<div class="mb-3"><Banner tone="danger" title="KRS ditolak dosen PA">Periksa beban SKS dan prasyarat, lalu ajukan ulang.</Banner></div>{:else if krs?.status === "SUBMITTED"}<div class="mb-3"><Banner tone="info">Menunggu persetujuan dosen PA ({db.get("mod_employees", student?.advisor_employee_id)?.full_name ?? "—"}).</Banner></div>{:else if krs?.status === "APPROVED"}<div class="mb-3"><Banner tone="success">KRS disetujui; kelas kuliah sudah final.</Banner></div>{/if}

<QueryView {query} skeleton="table" emptyTitle="Belum ada kelas dibuka" emptyDescription="BAAK belum membuka kelas kuliah semester ini.">
	{#snippet children(offerings)}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[600px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2"><span class="sr-only">Pilih</span></th><th class="px-2 py-2">Kode</th><th class="px-2 py-2">Mata kuliah</th><th class="px-2 py-2">Smt</th><th class="px-2 py-2">Jadwal</th><th class="px-2 py-2 text-right">SKS</th></tr></thead>
				<tbody>
					{#each offerings as o (o.id)}
						{@const c = course(o)}
						{@const why = blocked(o)}
						<tr class="border-t border-slate-100 {why ? 'text-slate-400' : ''}"><td class="px-3 py-2"><input type="checkbox" class="size-4 accent-teal-700" checked={chosen.includes(o.id)} disabled={!editable || (!!why && !chosen.includes(o.id))} onchange={() => toggle(o.id)} aria-label="Pilih {c?.name}" /></td><td class="px-2 py-2 font-mono text-xs">{c?.code}</td><td class="px-2 py-2">{c?.name} {o.class_name}{#if why}<span class="block text-xs text-amber-800">{why}</span>{/if}</td><td class="px-2 py-2">{c?.semester}</td><td class="px-2 py-2 text-slate-600">{DAY_NAMES[Number(o.day_of_week) % 7]} {minutesToClock(o.starts_minute)}</td><td class="px-2 py-2 text-right tabular-nums">{c?.sks}</td></tr>
					{/each}
				</tbody>
				<tfoot><tr class="border-t-2 border-slate-300 font-semibold"><td colspan="5" class="px-3 py-2">Total SKS (batas {limit})</td><td class="px-2 py-2 text-right tabular-nums {total > limit ? 'text-rose-700' : ''}">{total}</td></tr></tfoot>
			</table>
		</div>
		{#if editable}<div class="mt-4 flex justify-end"><Button variant="primary" icon="send" reason={total > limit ? `Melebihi batas ${limit} SKS (KRS_SKS_EXCEEDED).` : total === 0 ? "Pilih minimal satu mata kuliah." : null} onclick={submit}>Ajukan KRS</Button></div>{/if}
	{/snippet}
</QueryView>

<Dialog open={leave} title="Ajukan cuti akademik" description="Cuti maksimal 2 semester selama masa studi; biaya cuti ditagihkan." onClose={() => (leave = false)}>
	<label class="block text-sm"><span class="mb-1 block font-medium">Alasan</span><textarea bind:value={leaveReason} rows="4" class="w-full rounded-md border border-slate-300 p-3" placeholder="Jelaskan alasan cuti (min. 10 karakter)"></textarea></label>
	{#snippet footer()}<Button onclick={() => (leave = false)}>Batal</Button><Button variant="primary" reason={leaveReason.trim().length < 10 ? "Alasan minimal 10 karakter." : null} onclick={requestLeave}>Kirim ke BAAK</Button>{/snippet}
</Dialog>
