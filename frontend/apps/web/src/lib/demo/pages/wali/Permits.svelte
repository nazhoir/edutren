<script lang="ts">
	// Izin tidak masuk sekolah (sakit/izin) oleh wali; tercatat sebagai presensi I/S dengan lampiran. Izin asrama → menu Asrama.
	import { addDays, DEMO_TODAY, dateId, isoDate } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { wali } from "./ctx.svelte";

	let kind = $state<"SICK" | "PERMIT">("SICK");
	let date = $state(isoDate(addDays(DEMO_TODAY, 3)));
	let days = $state(1);
	let reason = $state("");
	let attachment = $state<string | null>(null);
	let error = $state("");
	const query = createQuery(() => db.where("mod_attendance", (a) => a.person_id === wali.currentId && (a.status === "SICK" || a.status === "PERMIT")).sort((a, b) => String(b.attendance_date).localeCompare(String(a.attendance_date))));

	async function submit() {
		error = "";
		if (!reason.trim()) return (error = "Alasan wajib diisi.");
		if (kind === "SICK" && days > 2 && !attachment) return (error = "Sakit lebih dari 2 hari wajib melampirkan surat dokter.");
		if (date < isoDate(DEMO_TODAY)) return (error = "Izin hanya untuk hari ini atau hari mendatang; koreksi tanggal lampau lewat wali kelas.");
		const childId = wali.currentId;
		const res = await perform(() => {
			for (let i = 0; i < days; i++) {
				const d = isoDate(addDays(new Date(`${date}T00:00:00+07:00`), i));
				if (db.first("mod_attendance", (a) => a.person_id === childId && a.attendance_date === d)) throw new Error(`ALREADY_RECORDED|Presensi ${dateId(d)} sudah tercatat.`);
				db.insert("mod_attendance", { person_id: childId, person_type: "STUDENT", attendance_date: d, method: "MANUAL", check_in: `${d}T00:00:00.000Z`, status: kind, note: `Diajukan wali: ${reason}${attachment ? " (lampiran)" : ""}` });
			}
			return days;
		}, { success: (n) => `Izin ${n} hari terkirim ke wali kelas.` });
		if (res.ok) {
			reason = "";
			attachment = null;
		}
	}
</script>

<PageHeader title="Izin tidak masuk" description="Untuk {wali.current?.full_name}. Izin pulang/keluar pondok diajukan setelah memilih pendaftaran Pondok di bagian atas." icon="door" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Izin" }]}>
	{#snippet actions()}<Button href="/demo/guardian/asrama" icon="home">Izin asrama</Button>{/snippet}
</PageHeader>

<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
	<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4">
		<fieldset><legend class="mb-1 text-sm font-medium">Jenis</legend><div class="flex gap-2">{#each [["SICK", "Sakit"], ["PERMIT", "Izin"]] as [v, l]}<label class="flex min-h-11 flex-1 items-center justify-center rounded-md border text-sm {kind === v ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" class="sr-only" checked={kind === v} onchange={() => (kind = v as "SICK")} />{l}</label>{/each}</div></fieldset>
		<div class="grid grid-cols-2 gap-2"><label class="text-sm"><span class="mb-1 block font-medium">Mulai</span><input type="date" bind:value={date} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label><label class="text-sm"><span class="mb-1 block font-medium">Lama (hari)</span><input type="number" min="1" max="14" bind:value={days} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label></div>
		<label class="block text-sm"><span class="mb-1 block font-medium">Alasan</span><textarea bind:value={reason} rows="3" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea></label>
		<div><span class="mb-1 block text-sm font-medium">Lampiran (surat dokter)</span><FileInput id="izin-file" value={attachment} onChange={(v) => (attachment = v)} accept="image/*,application/pdf" /></div>
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		<Button variant="primary" full icon="send" onclick={submit}>Kirim izin</Button>
	</section>
	<QueryView {query} skeleton="list" emptyTitle="Belum ada izin" emptyDescription="Riwayat izin dan sakit anak tampil di sini.">
		{#snippet children(rows)}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">{#each rows as a (a.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-32">{dateId(a.attendance_date)}</span><span class="flex-1 text-slate-600">{a.note ?? "—"}</span><StatusBadge value={a.status} /></li>{/each}</ul>
		{/snippet}
	</QueryView>
</div>
