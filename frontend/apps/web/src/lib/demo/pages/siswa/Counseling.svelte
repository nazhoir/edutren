<script lang="ts">
	// BK untuk siswa: ajukan sesi (rahasia), lihat jadwal sesi sendiri, hasil asesmen minat. Catatan konselor tidak tampil.
	import { dateTimeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const me = db.persona.studentId;
	let topic = $state("Belajar");
	let story = $state("");
	let when = $state("Istirahat kedua");
	let error = $state("");
	let anonymous = $state(false);
	const query = createQuery(() => db.where("bk_sessions", (s) => s.student_id === me).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));
	const assessments = $derived(db.where("bk_interest_assessments", (a) => a.student_id === me));
	const requests = $derived(db.where("bk_requests", (r) => r.student_id === me && r.is_anonymous !== true));

	async function request() {
		error = "";
		if (story.trim().length < 10) return (error = "Ceritakan singkat (minimal 10 karakter) agar konselor dapat bersiap.");
		const TOPIC: Record<string, string> = { Belajar: "BELAJAR", Pribadi: "PRIBADI", Teman: "SOSIAL", Sosial: "SOSIAL", Karier: "KARIR", "Studi lanjut": "KARIR", Perundungan: "PERUNDUNGAN" };
		const student = db.get("mod_students", me);
		const res = await perform(() => db.insert("bk_requests", { scope_type: "INSTITUTION", scope_id: student?.scope_id, student_id: me, requested_by: "SISWA", topic: TOPIC[topic] ?? "LAINNYA", description: `${story} (waktu: ${when})`, preferred_at: null, is_anonymous: anonymous, urgency: topic === "Perundungan" ? "SEGERA" : "BIASA", session_id: null, status: "NEW" }), { success: anonymous ? "Laporan anonim terkirim; identitasmu tidak ditampilkan." : "Permintaan terkirim ke guru BK. Hanya guru BK yang dapat membacanya." });
		if (res.ok) story = "";
	}
</script>

<PageHeader title="Konseling (BK)" description="Ruang aman untuk bercerita. Isi permintaan hanya dibaca guru BK." icon="heart" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Konseling" }]} />

<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
	<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Ajukan sesi</h2>
		<label class="block text-sm"><span class="mb-1 block font-medium">Topik</span><select bind:value={topic} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option>Belajar</option><option value="Teman">Pertemanan</option><option value="Pribadi">Keluarga & pribadi</option><option value="Karier">Karier & jurusan</option><option>Perundungan</option><option>Lainnya</option></select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Cerita singkat</span><textarea bind:value={story} rows="4" class="w-full rounded-md border px-3 py-2 {error ? 'border-rose-400' : 'border-slate-300'}"></textarea>{#if error}<span class="text-xs text-rose-700" role="alert">{error}</span>{/if}</label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Waktu yang nyaman</span><select bind:value={when} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option>Istirahat pertama</option><option>Istirahat kedua</option><option>Pulang sekolah</option></select></label>
		<label class="flex items-start gap-2 text-sm"><input type="checkbox" bind:checked={anonymous} class="mt-1 size-4 accent-teal-700" /><span>Kirim tanpa nama (untuk melaporkan perundungan yang dialami teman)</span></label>
		<Button variant="primary" full icon="send" onclick={request}>Kirim permintaan</Button>
		<Banner tone="info">Darurat? Hubungi guru BK langsung di ruang BK atau layanan SEJIWA 119 ext 8.</Banner>
	</section>
	<div class="space-y-4">
		{#if requests.length}<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Permintaan saya</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each requests as r (r.id)}<li class="flex flex-wrap items-center gap-2 py-2"><span class="min-w-0 flex-1 truncate">{String(r.description)}</span><StatusBadge value={r.status} /></li>{/each}</ul></section>{/if}
		<QueryView {query} skeleton="list" compact emptyTitle="Belum ada sesi" emptyDescription="Sesi konseling Anda akan tampil di sini.">
			{#snippet children(rows)}
				<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
					{#each rows as s (s.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-3 text-sm"><span class="flex-1">{s.trigger_source === "BOOKING" ? "Permintaan Anda" : "Undangan guru BK"}{s.scheduled_at ? ` · ${dateTimeId(s.scheduled_at)}` : " · menunggu jadwal"}</span><StatusBadge value={s.status} /></li>{/each}
				</ul>
			{/snippet}
		</QueryView>
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold">Hasil asesmen minat</h2>
			<ul class="mt-2 space-y-2 text-sm">{#each assessments as a (a.id)}{@const r = (a.result ?? {}) as Record<string, unknown>}<li class="rounded-md bg-slate-50 p-3">{a.instrument}{#if r.dominan}: dominan <strong>{r.dominan}</strong> · saran bidang {r.saran}{/if}{#if a.summary}<span class="block text-xs text-slate-600">{a.summary}</span>{/if}</li>{:else}<li class="text-slate-500">Belum mengikuti asesmen.</li>{/each}</ul>
		</section>
	</div>
</div>
