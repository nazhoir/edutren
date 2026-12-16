<script lang="ts">
	// Sambang (kunjungan wali) untuk santri mukim: hari kunjungan Jumat & Ahad, tiga sesi berkuota, pesan paling
	// lambat H-1, titip barang (barang terlarang ditolak), QR untuk pos keamanan, pembatalan, dan riwayat.
	import { addDays, DEMO_TODAY, dateId, dayDateId, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { wali } from "./ctx.svelte";

	// Label sesi (dengan jam) dari ENUM_LABELS: Pagi 08.00–10.00, Siang 13.00–15.00, Sore 15.30–17.00.
	const SLOTS = [{ key: "PAGI" }, { key: "SIANG" }, { key: "SORE" }];
	const QUOTA = 30;
	const FORBIDDEN = /\b(hp|handphone|ponsel|gawai|tablet|rokok|vape|korek|tunai)\b/i;
	const today = isoDate(DEMO_TODAY);
	/** Hari kunjungan empat pekan ke depan (Jumat & Ahad), dipesan paling lambat H-1. */
	const DAYS = Array.from({ length: 28 }, (_, i) => isoDate(addDays(DEMO_TODAY, i + 1))).filter((d) => [0, 5].includes(new Date(`${d}T00:00:00Z`).getUTCDay()));
	/** Sesi yang ditiadakan (sesuai pengumuman pondok) dan libur semester saat santri pulang. */
	const CLOSED: Record<string, string> = { "2026-12-13:PAGI": "Ditiadakan (ujian tahfidz)" };
	const HOLIDAY = { from: "2026-12-24", to: "2027-01-03", label: "Libur semester" };

	const studentId = $derived(wali.currentId);
	const guardian = $derived(db.get("core_persons", db.persona.guardianPersonId));
	const placement = $derived(db.first("edu_dorm_placements", (p) => p.student_id === studentId && p.status === "ACTIVE"));
	const pulang = $derived(db.where("edu_leave_permits", (p) => p.student_id === studentId && p.kind === "PULANG" && (p.status === "APPROVED" || p.status === "REQUESTED")));
	const active = $derived(db.first("pst_visits", (v) => v.student_id === studentId && v.status === "BOOKED" && String(v.visit_on) >= today));
	const query = createQuery(() => db.where("pst_visits", (v) => v.student_id === studentId).sort((a, b) => String(b.visit_on).localeCompare(String(a.visit_on))), { isEmpty: () => false });

	let booking = $state(false);
	let form = $state({ date: DAYS[0] ?? today, slot: "SIANG", purpose: "SAMBANG", items: "" });
	let error = $state("");
	let qr = $state<Row | null>(null);
	const date = $derived(form.date || DAYS[0] || today);

	/** Terisi = pemesanan tercatat + pemesanan keluarga santri lain (simulasi agar kuota terlihat). */
	function filled(day: string, slot: string): number {
		const booked = db.count("pst_visits", (v) => v.visit_on === day && v.slot === slot && v.status !== "CANCELLED");
		const i = DAYS.indexOf(day);
		const j = SLOTS.findIndex((s) => s.key === slot);
		const others = i === 1 && slot === "PAGI" ? QUOTA : (i * 7 + j * 11 + 5) % 24;
		return Math.min(QUOTA, booked + others);
	}

	function closed(day: string, slot: string): string | null {
		if (day >= HOLIDAY.from && day <= HOLIDAY.to) return HOLIDAY.label;
		return CLOSED[`${day}:${slot}`] ?? null;
	}

	function onPulang(day: string): Row | undefined {
		return pulang.find((p) => String(p.starts_at).slice(0, 10) <= day && String(p.ends_at).slice(0, 10) >= day);
	}

	async function book() {
		error = "";
		if (!placement) return (error = "Sambang hanya untuk santri mukim (VISIT_NOT_RESIDENT).");
		if (active) return (error = "Masih ada jadwal sambang aktif; batalkan dulu bila ingin mengganti (VISIT_ACTIVE_EXISTS).");
		const why = closed(date, form.slot);
		if (why) return (error = `Sesi tidak tersedia: ${why} (VISIT_SLOT_CLOSED).`);
		if (filled(date, form.slot) >= QUOTA) return (error = "Sesi ini penuh; pilih sesi atau hari lain (VISIT_SLOT_FULL).");
		if (FORBIDDEN.test(form.items)) return (error = "Titipan memuat barang terlarang (gawai, rokok, uang tunai). Uang saku dikirim lewat dompet.");
		const permit = onPulang(date);
		if (form.purpose === "JEMPUT_PULANG" && (!permit || permit.status !== "APPROVED" || String(permit.starts_at).slice(0, 10) !== date)) return (error = "Jemput pulang memerlukan izin pulang yang sudah disetujui mulai tanggal itu (menu Izin pulang).");
		if (form.purpose !== "JEMPUT_PULANG" && permit) return (error = "Pada tanggal itu santri sedang izin pulang.");
		const res = await perform(
			() =>
				db.insert("pst_visits", { scope_type: "INSTITUTION", scope_id: wali.unitId, visit_on: date, slot: form.slot, student_id: studentId, guardian_name: String(guardian?.full_name ?? "Wali"), purpose: form.purpose, items_note: form.items.trim() || null, status: "BOOKED" }),
			{ success: "Jadwal sambang tersimpan; tunjukkan QR di pos keamanan." },
		);
		if (res.ok) {
			booking = false;
			form = { date: DAYS[0] ?? today, slot: "SIANG", purpose: "SAMBANG", items: "" };
		}
	}

	function cancel(v: Row) {
		perform(() => db.update("pst_visits", v.id, { status: "CANCELLED" }), { success: "Jadwal sambang dibatalkan; kuota dikembalikan." });
	}
</script>

<PageHeader title="Sambang {wali.firstName}" description="Kunjungan wali setiap Jumat & Ahad (kecuali libur semester). Pesan paling lambat H-1; kuota {QUOTA} keluarga per sesi." icon="calendar" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Sambang" }]}>
	{#snippet actions()}<Button variant="primary" icon="plus" reason={!placement ? "Hanya untuk santri mukim." : active ? "Sudah ada jadwal sambang aktif." : null} onclick={() => (booking = true)}>Pesan jadwal</Button>{/snippet}
</PageHeader>

{#if !placement}
	<Banner tone="info" title="{wali.firstName} tidak tinggal di asrama">Sambang berlaku untuk santri mukim. Pilih pendaftaran pondok di bagian atas bila anak juga mondok.</Banner>
{:else}
	{#if active}
		<section class="mb-4 flex flex-wrap items-center gap-4 rounded-lg border border-teal-200 bg-teal-50 p-4">
			<QrCode value="SAMBANG:{active.id}" size={96} label="QR sambang" />
			<div class="min-w-0 flex-1 text-sm">
				<p class="font-semibold">{dayDateId(active.visit_on)} · {enumLabel(active.slot)}</p>
				<p class="text-slate-700">{enumLabel(active.purpose)}{active.items_note ? ` · titip: ${String(active.items_note)}` : ""}</p>
				<p class="mt-1 text-xs text-slate-600">Tunjukkan QR dan KTP di pos keamanan; bertemu di aula tamu, bukan di kamar.</p>
			</div>
			<div class="flex flex-wrap gap-2"><Button size="sm" icon="qr" onclick={() => (qr = active)}>Perbesar QR</Button><Button size="sm" variant="ghost" icon="x" onclick={() => cancel(active)}>Batalkan</Button></div>
		</section>
	{/if}
	<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="text-sm font-semibold">Ketersediaan sesi</h2>
		<div class="mt-2 overflow-x-auto">
			<table class="w-full min-w-[440px] text-sm">
				<thead class="text-left text-xs text-slate-600"><tr><th class="py-1.5 pr-2">Hari</th>{#each SLOTS as s (s.key)}<th class="px-2 py-1.5">{enumLabel(s.key)}</th>{/each}</tr></thead>
				<tbody>
					{#each DAYS as d (d)}
						<tr class="border-t border-slate-100">
							<td class="py-1.5 pr-2 whitespace-nowrap">{dayDateId(d).split(",")[0]}, {dateId(d)}</td>
							{#each SLOTS as s (s.key)}
								{@const n = filled(d, s.key)}
								<td class="px-2 py-1.5">{#if closed(d, s.key)}<span class="text-xs text-slate-500">{closed(d, s.key)}</span>{:else if onPulang(d)}<span class="text-xs text-slate-500">izin pulang</span>{:else if n >= QUOTA}<span class="text-xs font-medium text-rose-700">Penuh</span>{:else}<span class="tabular-nums {QUOTA - n <= 5 ? 'text-amber-800' : 'text-slate-700'}">{QUOTA - n} sisa</span>{/if}</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>
{/if}

<QueryView {query} skeleton="list" emptyTitle="Belum ada riwayat sambang">
	{#snippet children(rows)}
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold">Riwayat kunjungan</h2>
			<ul class="mt-2 divide-y divide-slate-100">
				{#each rows as v (v.id)}
					<li class="flex flex-wrap items-center gap-2 py-2 text-sm"><span class="min-w-0 flex-1"><span class="font-medium">{dateId(v.visit_on)} · {enumLabel(v.slot)}</span><span class="block text-xs text-slate-500">{enumLabel(v.purpose)} · {v.guardian_name}{v.items_note ? ` · titip: ${String(v.items_note)}` : ""}</span></span><StatusBadge value={v.status} /></li>
				{:else}
					<li class="py-2 text-sm text-slate-500">Belum ada kunjungan.</li>
				{/each}
			</ul>
		</section>
	{/snippet}
</QueryView>

<Dialog open={booking} title="Pesan jadwal sambang" description="Untuk {String(wali.current?.full_name ?? '')}." onClose={() => (booking = false)}>
	<div class="space-y-3">
		<label class="block text-sm"><span class="mb-1 block font-medium">Hari kunjungan</span><select bind:value={form.date} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each DAYS as d (d)}{@const off = SLOTS.every((s) => closed(d, s.key))}<option value={d} disabled={off}>{dayDateId(d)}{off ? ` — ${closed(d, "PAGI")}` : ""}</option>{/each}</select></label>
		<fieldset><legend class="mb-1 text-sm font-medium">Sesi</legend><div class="grid gap-2 sm:grid-cols-3">{#each SLOTS as s (s.key)}{@const left = QUOTA - filled(date, s.key)}{@const off = closed(date, s.key)}<label class="flex min-h-11 items-center gap-2 rounded-md border px-3 text-sm {form.slot === s.key ? 'border-teal-600 bg-teal-50' : 'border-slate-300'} {left <= 0 || off ? 'opacity-60' : ''}"><input type="radio" name="visit-slot" value={s.key} bind:group={form.slot} disabled={left <= 0 || !!off} class="accent-teal-700" /><span>{enumLabel(s.key)}<span class="block text-xs text-slate-500">{off ? off.toLowerCase() : left <= 0 ? "penuh" : `${left} sisa`}</span></span></label>{/each}</div></fieldset>
		<label class="block text-sm"><span class="mb-1 block font-medium">Keperluan</span><select bind:value={form.purpose} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3">{#each ["SAMBANG", "ANTAR_BARANG", "JEMPUT_PULANG"] as p (p)}<option value={p}>{enumLabel(p)}</option>{/each}</select></label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Titip barang (opsional)</span><input bind:value={form.items} class="min-h-11 w-full rounded-md border border-slate-300 px-3" placeholder="mis. kitab, baju ganti, obat" /></label>
		{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
		<Banner tone="info">Dilarang menitipkan gawai, rokok, dan uang tunai. Uang saku dikirim lewat dompet santri.</Banner>
	</div>
	{#snippet footer()}<Button onclick={() => (booking = false)}>Batal</Button><Button variant="primary" icon="send" onclick={book}>Simpan jadwal</Button>{/snippet}
</Dialog>

<Dialog open={!!qr} title="QR sambang" size="sm" onClose={() => (qr = null)}>
	{#if qr}<div class="grid place-items-center gap-2 text-center text-sm"><QrCode value="SAMBANG:{qr.id}" size={200} label="QR sambang" /><p class="font-medium">{dayDateId(qr.visit_on)} · {enumLabel(qr.slot)}</p><p class="text-slate-600">{wali.current?.full_name} · {qr.guardian_name}</p></div>{/if}
</Dialog>
