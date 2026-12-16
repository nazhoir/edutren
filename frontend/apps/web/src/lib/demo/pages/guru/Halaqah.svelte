<script lang="ts">
	// Halaqah tahfidz ustadz: catat setoran (ziyadah/muraja'ah/tasmi') per santri dengan surah, ayat,
	// dan nilai kelancaran; lihat progres juz dan ujian berikutnya.
	import { dateId, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const SURAH: [number, string, number][] = [[30, "An-Naba'", 40], [30, "An-Nazi'at", 46], [30, "'Abasa", 42], [29, "Al-Mulk", 30], [29, "Al-Qalam", 52], [29, "Al-Haqqah", 52], [28, "Al-Mujadilah", 22], [28, "Al-Hasyr", 24], [27, "Ar-Rahman", 78], [26, "Al-Hujurat", 18]];
	let santri = $state<Row | null>(null);
	let form = $state({ kind: "ZIYADAH", surah: "Al-Mulk", from: 1, to: 5, grade: "B", note: "" });
	let formError = $state("");

	const query = createQuery(() => {
		const me = db.persona.teacherEmployeeId;
		const halaqahs = db.where("pst_halaqahs", (h) => h.mentor_employee_id === me && h.status === "ACTIVE");
		return halaqahs.map((h) => ({ h, members: db.where("pst_halaqah_members", (m) => m.halaqah_id === h.id).map((m) => db.get("mod_students", m.student_id)).filter((s): s is Row => !!s) }));
	}, { isEmpty: (rows) => rows.length === 0 });

	function last(s: Row): Row | undefined {
		return db.where("edu_tahfidz_logs", (l) => l.student_id === s.id).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)))[0];
	}

	function open(s: Row) {
		const prev = last(s);
		const surah = SURAH.find(([, n]) => n === prev?.surah) ?? SURAH[3];
		santri = s;
		form = { kind: "ZIYADAH", surah: String(surah?.[1] ?? "Al-Mulk"), from: prev && prev.surah === surah?.[1] ? Number(prev.ayah_to) + 1 : 1, to: prev && prev.surah === surah?.[1] ? Math.min(Number(surah?.[2]), Number(prev.ayah_to) + 6) : 6, grade: "B", note: "" };
		formError = "";
	}

	async function save(halaqah: Row) {
		const s = santri;
		if (!s) return;
		const total = SURAH.find(([, n]) => n === form.surah)?.[2] ?? 300;
		if (form.from < 1 || form.to < form.from || form.to > total) return void (formError = `Ayat harus 1–${total} dan "sampai" ≥ "dari".`);
		const res = await perform(() => db.insert("edu_tahfidz_logs", { scope_type: "INSTITUTION", scope_id: s.scope_id, student_id: s.id, surah: form.surah, ayah_from: form.from, ayah_to: form.to, grade: form.grade, note: form.note || null, recorded_on: isoDate(new Date()), kind: form.kind, juz: SURAH.find(([, n]) => n === form.surah)?.[0] ?? null, halaqah_id: halaqah.id }), { success: `Setoran ${String(s.full_name)} tercatat; wali melihatnya di portal.` });
		if (res.ok) santri = null;
	}
</script>

<PageHeader title="Halaqah & setoran" description="Catat setoran hafalan santri halaqah Anda. Nilai: A lancar tanpa salah · B 1–2 salah · C 3–5 salah · D ulang." icon="book" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Halaqah" }]} />

<QueryView {query} skeleton="list" emptyTitle="Belum memegang halaqah" emptyDescription="Koordinator tahfidz belum menugaskan halaqah kepada Anda.">
	{#snippet children(rows)}
		{#each rows as { h, members } (h.id)}
			<section class="mb-4">
				<h2 class="mb-2 text-sm font-semibold">{h.name} <span class="font-normal text-slate-500">· {h.schedule_note} · target {h.target_juz} juz/tahun</span></h2>
				<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
					{#each members as s (s.id)}
						{@const l = last(s)}
						{@const exam = db.first("pst_tahfidz_exams", (e) => e.student_id === s.id && e.status === "SCHEDULED")}
						<li class="flex flex-wrap items-center gap-2 px-3 py-2.5">
							<span class="min-w-0 flex-1"><span class="block truncate text-sm font-medium">{s.full_name}</span><span class="block text-xs text-slate-500">{l ? `${dateId(l.recorded_on)} · ${String(l.surah)} ${String(l.ayah_from)}–${String(l.ayah_to)} · ${enumLabel(l.kind)} · nilai ${String(l.grade)}` : "Belum ada setoran"}{exam ? ` · ujian juz ${String(exam.juz)} ${dateId(exam.exam_on)}` : ""}</span></span>
							<Button size="sm" variant="primary" icon="plus" onclick={() => open(s)}>Setoran</Button>
						</li>
					{/each}
				</ul>
			</section>
			<Dialog open={!!santri && members.some((m) => m.id === santri?.id)} title="Setoran {santri?.full_name ?? ''}" onClose={() => (santri = null)}>
				<div class="space-y-3">
					<div class="flex flex-wrap gap-1" role="radiogroup" aria-label="Jenis setoran">{#each ["ZIYADAH", "MURAJAAH", "TASMI"] as k (k)}<button type="button" role="radio" aria-checked={form.kind === k} class="min-h-10 rounded-full px-3 text-sm ring-1 ring-inset {form.kind === k ? 'bg-teal-700 text-white ring-teal-700' : 'ring-slate-300'}" onclick={() => (form.kind = k)}>{enumLabel(k)}</button>{/each}</div>
					<label class="block text-sm"><span class="mb-1 block font-medium">Surah</span><select bind:value={form.surah} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each SURAH as [juz, name, total] (name)}<option value={name}>{name} (juz {juz}, {total} ayat)</option>{/each}</select></label>
					<div class="grid grid-cols-2 gap-3"><label class="text-sm"><span class="mb-1 block font-medium">Dari ayat</span><input type="number" min="1" bind:value={form.from} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label><label class="text-sm"><span class="mb-1 block font-medium">Sampai ayat</span><input type="number" min="1" bind:value={form.to} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label></div>
					<div class="flex flex-wrap gap-1" role="radiogroup" aria-label="Nilai">{#each ["A", "B", "C", "D"] as g (g)}<button type="button" role="radio" aria-checked={form.grade === g} class="grid min-h-11 min-w-11 place-items-center rounded-md text-sm font-semibold ring-1 ring-inset {form.grade === g ? 'bg-teal-700 text-white ring-teal-700' : 'ring-slate-300'}" onclick={() => (form.grade = g)}>{g}</button>{/each}</div>
					<label class="block text-sm"><span class="mb-1 block font-medium">Catatan tajwid/makhraj</span><input bind:value={form.note} placeholder="mis. perbaiki mad thabi'i" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					{#if formError}<p class="text-sm text-rose-700">{formError}</p>{/if}
				</div>
				{#snippet footer()}<Button onclick={() => (santri = null)}>Batal</Button><Button variant="primary" onclick={() => save(h)}>Simpan setoran</Button>{/snippet}
			</Dialog>
		{/each}
		<p class="text-xs text-slate-500">Ujian per juz (kelancaran 50%, tajwid 30%, fashahah 20%) dijadwalkan koordinator tahfidz; status <StatusBadge value="SCHEDULED" /> tampil di sini.</p>
	{/snippet}
</QueryView>
