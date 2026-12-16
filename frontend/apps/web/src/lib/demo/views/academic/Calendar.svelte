<script lang="ts">
	// Kalender akademik bulanan: agenda per jenis (libur, ujian, kegiatan, rapat, rapor), tanggal hijriah,
	// dan hitungan hari efektif belajar (hari sekolah dikurangi libur).
	import { dateId, hijriDayId, hijriMonthId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const MONTHS = ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"];
	const DAYS = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
	const KIND_CLASS: Record<string, string> = { LIBUR: "bg-rose-100 text-rose-900", UJIAN: "bg-amber-100 text-amber-900", KEGIATAN: "bg-sky-100 text-sky-900", RAPAT: "bg-violet-100 text-violet-900", RAPOR: "bg-emerald-100 text-emerald-900", MPLS: "bg-teal-100 text-teal-900" };
	let year = $state(2026);
	let month = $state(11);

	const useHijri = $derived(demo.calendar === "HIJRI");
	const hijriMonth = $derived.by(() => {
		if (!useHijri) return "";
		const first = new Date(Date.UTC(year, month, 1));
		const last = new Date(Date.UTC(year, month + 1, 0));
		const a = hijriMonthId(first);
		const b = hijriMonthId(last);
		return a === b ? a : `${a} – ${b}`;
	});

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		return scoped("edu_calendar_events").sort((a, b) => String(a.starts_on).localeCompare(String(b.starts_on)));
	});

	function iso(d: Date): string {
		return d.toISOString().slice(0, 10);
	}

	const cells = $derived.by(() => {
		const first = new Date(Date.UTC(year, month, 1));
		const offset = (first.getUTCDay() + 6) % 7;
		const days = new Date(Date.UTC(year, month + 1, 0)).getUTCDate();
		const out: (Date | null)[] = Array.from({ length: offset }, () => null);
		for (let d = 1; d <= days; d++) out.push(new Date(Date.UTC(year, month, d)));
		while (out.length % 7) out.push(null);
		return out;
	});

	function eventsOn(events: Row[], date: Date): Row[] {
		const day = iso(date);
		return events.filter((e) => String(e.starts_on) <= day && String(e.ends_on) >= day);
	}

	function effectiveDays(events: Row[]): number {
		let n = 0;
		for (const c of cells) {
			if (!c) continue;
			const dow = c.getUTCDay();
			const schoolDay = demo.institution === "PESANTREN" ? dow !== 5 : dow !== 0 && dow !== 6;
			if (schoolDay && !eventsOn(events, c).some((e) => e.kind === "LIBUR")) n++;
		}
		return n;
	}

	function shift(delta: number) {
		const m = month + delta;
		year += Math.floor(m / 12);
		month = ((m % 12) + 12) % 12;
	}
</script>

<PageHeader title={view.label} description="Agenda akademik lembaga aktif. Hari efektif dihitung dari hari sekolah dikurangi hari libur{demo.institution === 'PESANTREN' ? ' (pondok libur hari Jumat)' : ''}. Kalender: {demo.calendar === 'HIJRI' ? 'Hijriah' : 'Masehi'}." icon="calendar" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button href="/demo/admin/modules/{module.code}/agenda">Daftar agenda</Button>{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/{module.code}/agenda/baru">Tambah agenda</Button>{/if}{/snippet}
</PageHeader>

<QueryView {query} skeleton="table" emptyTitle="Belum ada agenda" emptyDescription="Tambahkan libur, ujian, rapat, dan pembagian rapor.">
	{#snippet children(events)}
		<div class="mb-3 flex flex-wrap items-center gap-2">
			<Button size="sm" icon="chevron-left" onclick={() => shift(-1)} label="Bulan sebelumnya" />
			<div class="min-w-40 text-center">
				<h2 class="text-base font-semibold">{MONTHS[month]} {year}</h2>
				{#if useHijri}<p class="text-xs text-slate-500">{hijriMonth}</p>{/if}
			</div>
			<Button size="sm" icon="chevron-right" onclick={() => shift(1)} label="Bulan berikutnya" />
			<span class="ml-auto rounded-full bg-teal-50 px-3 py-1 text-sm font-medium text-teal-900">{effectiveDays(events)} hari efektif</span>
		</div>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<div class="grid min-w-[640px] grid-cols-7">
				{#each DAYS as d (d)}<div class="border-b border-slate-200 bg-slate-50 px-2 py-1.5 text-center text-xs font-semibold text-slate-600">{d}</div>{/each}
				{#each cells as c, i (i)}
					<div class="min-h-24 border-b border-l border-slate-100 p-1.5 first:border-l-0 {c && iso(c) === '2026-12-11' ? 'bg-teal-50/60' : ''}">
						{#if c}
							<div class="flex items-baseline justify-between"><span class="text-xs font-semibold {c.getUTCDay() === 0 || (demo.institution === 'PESANTREN' && c.getUTCDay() === 5) ? 'text-rose-700' : 'text-slate-700'}">{c.getUTCDate()}</span>{#if useHijri}<span class="text-[10px] text-slate-500">{hijriDayId(c)}</span>{/if}</div>
							{#each eventsOn(events, c).slice(0, 2) as e (e.id)}<p class="mt-1 truncate rounded px-1 text-[10px] {KIND_CLASS[String(e.kind)] ?? 'bg-slate-100'}" title={String(e.title)}>{e.title}</p>{/each}
							{#if eventsOn(events, c).length > 2}<p class="mt-0.5 text-[10px] text-slate-500">+{eventsOn(events, c).length - 2} lagi</p>{/if}
						{/if}
					</div>
				{/each}
			</div>
		</div>
		<h2 class="mt-5 mb-2 text-sm font-semibold">Agenda {MONTHS[month]} {year}</h2>
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each events.filter((e) => String(e.ends_on) >= `${year}-${String(month + 1).padStart(2, "0")}-01` && String(e.starts_on) <= `${year}-${String(month + 1).padStart(2, "0")}-31`) as e (e.id)}
				<li class="flex flex-wrap items-center gap-3 px-3 py-2.5 sm:px-4"><span class="rounded px-2 py-0.5 text-xs {KIND_CLASS[String(e.kind)] ?? 'bg-slate-100'}">{enumLabel(e.kind)}</span><span class="min-w-0 flex-1 text-sm"><a href="/demo/admin/modules/{module.code}/agenda/{e.id}" class="font-medium hover:text-teal-800">{e.title}</a><span class="block text-xs text-slate-500">{dateId(e.starts_on)}{e.ends_on !== e.starts_on ? ` – ${dateId(e.ends_on)}` : ""} · untuk {enumLabel(e.audience).toLowerCase()}</span></span>{#if e.is_effective_day}<StatusBadge value="ACTIVE" label="Hari efektif" />{/if}</li>
			{:else}
				<li class="px-4 py-3 text-sm text-slate-500">Tidak ada agenda bulan ini.</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
