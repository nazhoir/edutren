<script lang="ts">
	// Rekap presensi (orang × tanggal) dengan kode H/T/I/S/A/C; klik sel untuk koreksi (alasan wajib).
	import { DAY_NAMES } from "../core/labels";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Button from "../ui/Button.svelte";
	import Dialog from "../ui/Dialog.svelte";

	interface Props {
		people: Row[];
		personType: "STUDENT" | "GTK";
		dates: string[];
		editable?: boolean;
	}

	const { people, personType, dates, editable = false }: Props = $props();
	const CODE: Record<string, [string, string]> = {
		PRESENT: ["H", "bg-emerald-50 text-emerald-800"],
		LATE: ["T", "bg-amber-50 text-amber-900"],
		PERMIT: ["I", "bg-sky-50 text-sky-800"],
		SICK: ["S", "bg-violet-50 text-violet-800"],
		ABSENT: ["A", "bg-rose-50 text-rose-800"],
		LEAVE: ["C", "bg-slate-100 text-slate-700"],
	};
	let editing = $state<{ person: Row; date: string; row?: Row } | null>(null);
	let status = $state("PRESENT");
	let reason = $state("");
	let error = $state("");

	const recordOf = (person: Row, date: string) => db.first("mod_attendance", (a) => a.person_id === person.id && a.attendance_date === date);

	async function saveCorrection() {
		if (!editing) return;
		if (!reason.trim()) return (error = "Alasan koreksi wajib diisi (tercatat di audit).");
		const target = editing;
		const res = await perform(() => {
			if (target.row) db.update("mod_attendance", target.row.id, { status, note: reason });
			else db.insert("mod_attendance", { person_id: target.person.id, person_type: personType, attendance_date: target.date, method: "MANUAL", check_in: `${target.date}T00:15:00.000Z`, status, note: reason });
			db.insert("core_audit_logs", { user_id: db.persona.adminUserId, module_code: "attendance", action: "ATTENDANCE_CORRECTED", entity: "mod_attendance", entity_id: target.row?.id ?? null, detail: `${String(target.person.full_name)} ${target.date}: ${status} — ${reason}`, ip_address: "10.10.0.15" });
			return true;
		}, { success: "Presensi dikoreksi." });
		if (res.ok) editing = null;
	}
</script>

<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
	<table class="w-full min-w-[760px] text-sm">
		<caption class="sr-only">Rekap presensi</caption>
		<thead class="bg-slate-50 text-xs text-slate-600">
			<tr>
				<th scope="col" class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Nama</th>
				{#each dates as d}{@const dt = new Date(`${d}T00:00:00Z`)}<th scope="col" class="px-1 py-2 text-center font-medium"><span class="block">{DAY_NAMES[dt.getUTCDay()]?.slice(0, 3)}</span><span class="block text-slate-500">{dt.getUTCDate()}/{dt.getUTCMonth() + 1}</span></th>{/each}
				<th scope="col" class="px-2 py-2 text-center">H</th><th scope="col" class="px-2 py-2 text-center">A</th><th scope="col" class="px-2 py-2 text-center">%</th>
			</tr>
		</thead>
		<tbody>
			{#each people as p (p.id)}
				{@const recs = dates.map((d) => recordOf(p, d))}
				{@const present = recs.filter((r) => r && (r.status === "PRESENT" || r.status === "LATE")).length}
				<tr class="border-t border-slate-100">
					<th scope="row" class="sticky left-0 bg-white px-3 py-1.5 text-left font-medium text-slate-900">{p.full_name}</th>
					{#each dates as d, i}
						{@const r = recs[i]}
						{@const code = r ? (CODE[String(r.status)] ?? ["?", "bg-slate-100"]) : ["·", "text-slate-300"]}
						<td class="px-0.5 py-1 text-center">
							{#if editable}
								<button type="button" class="inline-grid size-8 place-items-center rounded text-xs font-semibold {code[1]} hover:ring-2 hover:ring-teal-400" aria-label="{p.full_name} {d}: {r ? r.status : 'belum ada'} — koreksi" onclick={() => { editing = { person: p, date: d, row: r }; status = String(r?.status ?? "PRESENT"); reason = ""; error = ""; }}>{code[0]}</button>
							{:else}
								<span class="inline-grid size-8 place-items-center rounded text-xs font-semibold {code[1]}" title={r ? String(r.status) : "Belum ada"}>{code[0]}</span>
							{/if}
						</td>
					{/each}
					<td class="px-2 text-center tabular-nums">{present}</td>
					<td class="px-2 text-center tabular-nums text-rose-700">{recs.filter((r) => r?.status === "ABSENT").length}</td>
					<td class="px-2 text-center font-semibold tabular-nums">{dates.length ? Math.round((present / dates.length) * 100) : 0}</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>
<p class="mt-2 text-xs text-slate-600">H hadir · T terlambat · I izin · S sakit · A alpa · C cuti · titik = belum tercatat{editable && demo.can("ACADEMIC_WRITE") ? " · klik sel untuk koreksi" : ""}.</p>

<Dialog open={!!editing} title="Koreksi presensi" description={editing ? `${String(editing.person.full_name)} · ${editing.date}` : ""} size="sm" onClose={() => (editing = null)}>
	<div class="space-y-3">
		<label class="block text-sm"><span class="mb-1 block font-medium">Status</span>
			<select bind:value={status} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option value="PRESENT">Hadir</option><option value="LATE">Terlambat</option><option value="PERMIT">Izin</option><option value="SICK">Sakit</option><option value="ABSENT">Alpa</option><option value="LEAVE">Cuti</option></select>
		</label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Alasan koreksi *</span><textarea bind:value={reason} rows="3" class="w-full rounded-md border px-3 py-2 {error ? 'border-rose-400' : 'border-slate-300'}"></textarea>{#if error}<span class="text-xs text-rose-700" role="alert">{error}</span>{/if}</label>
	</div>
	{#snippet footer()}<Button onclick={() => (editing = null)}>Batal</Button><Button variant="primary" onclick={saveCorrection}>Simpan koreksi</Button>{/snippet}
</Dialog>
