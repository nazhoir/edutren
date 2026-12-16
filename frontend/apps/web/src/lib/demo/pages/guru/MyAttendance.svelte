<script lang="ts">
	// Presensi pribadi GTK: GPS dengan geofence 100 m (di dalam/di luar), QR, riwayat.
	import { dateId, timeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const me = db.persona.teacherEmployeeId;
	let location = $state<"inside" | "outside" | "denied">("inside");
	let locating = $state(false);
	let result = $state<{ tone: "success" | "danger" | "warning"; text: string } | null>(null);
	const query = createQuery(() => db.where("mod_attendance", (a) => a.person_id === me).sort((a, b) => String(b.attendance_date).localeCompare(String(a.attendance_date))));
	const today = $derived(db.first("mod_attendance", (a) => a.person_id === me && a.attendance_date === "2026-12-11"));

	async function checkIn(kind: "in" | "out") {
		result = null;
		locating = true;
		await new Promise((r) => setTimeout(r, 700));
		locating = false;
		if (location === "denied") return (result = { tone: "danger", text: "Izin lokasi ditolak peramban. Aktifkan lokasi atau gunakan QR di ruang guru (GPS_REQUIRED)." });
		if (location === "outside") return (result = { tone: "danger", text: "Anda berada 1,2 km dari sekolah; di luar radius 100 m (OUTSIDE_GEOFENCE)." });
		const res = await perform(() => {
			if (kind === "in") {
				if (today) throw new Error("ALREADY_RECORDED|Presensi masuk hari ini sudah tercatat.");
				return db.insert("mod_attendance", { person_id: me, person_type: "GTK", attendance_date: "2026-12-11", method: "GPS", check_in: new Date().toISOString(), latitude: -6.9175, longitude: 107.6191, status: "PRESENT" });
			}
			if (!today) throw new Error("NO_CHECK_IN|Belum ada presensi masuk hari ini.");
			return db.update("mod_attendance", today.id, { check_out: new Date().toISOString() });
		}, { success: kind === "in" ? "Presensi masuk tercatat." : "Presensi pulang tercatat." });
		if (res.ok) result = { tone: "success", text: kind === "in" ? "Selamat bekerja!" : "Terima kasih, hati-hati di jalan." };
	}
</script>

<PageHeader title="Presensi saya" description="Jumat, 11 Desember 2026 · jam masuk 07.00, pulang 15.00" icon="map-pin" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Presensi saya" }]} />

<div class="grid gap-4 lg:grid-cols-[24rem_1fr]">
	<section class="space-y-4 rounded-lg border border-slate-200 bg-white p-5 text-center">
		<div class="mx-auto grid size-24 place-items-center rounded-full {today ? 'bg-emerald-50 text-emerald-700' : 'bg-slate-100 text-slate-500'}"><Icon name={today ? "check-circle" : "map-pin"} size={40} /></div>
		{#if today}<p class="text-sm">Masuk {timeId(today.check_in)}{today.check_out ? ` · pulang ${timeId(today.check_out)}` : ""}</p><StatusBadge value={today.status} size="md" />{:else}<p class="text-sm text-slate-600">Belum presensi hari ini.</p>{/if}
		<fieldset class="text-left"><legend class="mb-1 text-xs font-semibold text-slate-500 uppercase">Simulasi lokasi</legend>
			<div class="flex flex-wrap gap-1">{#each [["inside", "Di sekolah"], ["outside", "Di luar radius"], ["denied", "Izin lokasi ditolak"]] as [v, l]}<label class="rounded-full px-2.5 py-1 text-xs ring-1 ring-inset {location === v ? 'bg-teal-700 text-white ring-teal-700' : 'ring-slate-300'}"><input type="radio" name="loc" class="sr-only" checked={location === v} onchange={() => (location = v as "inside")} />{l}</label>{/each}</div>
		</fieldset>
		<div class="grid grid-cols-2 gap-2">
			<Button variant="primary" icon="log-in" loading={locating} reason={today ? "Sudah presensi masuk." : null} onclick={() => checkIn("in")}>Masuk</Button>
			<Button icon="logout" loading={locating} reason={!today ? "Belum presensi masuk." : today.check_out ? "Sudah presensi pulang." : null} onclick={() => checkIn("out")}>Pulang</Button>
		</div>
		{#if result}<Banner tone={result.tone}>{result.text}</Banner>{/if}
		<p class="text-xs text-slate-500">Alternatif: pindai QR di ruang guru atau tempel kartu di mesin sidik jari.</p>
	</section>
	<QueryView {query} skeleton="list" emptyTitle="Belum ada riwayat" emptyDescription="Riwayat presensi Anda akan muncul di sini.">
		{#snippet children(rows)}
			<section class="rounded-lg border border-slate-200 bg-white">
				<h2 class="border-b border-slate-200 px-4 py-3 text-sm font-semibold">Riwayat 2 minggu</h2>
				<ul class="divide-y divide-slate-100">{#each rows as a (a.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-32">{dateId(a.attendance_date)}</span><span class="flex-1 text-slate-600">{timeId(a.check_in)}{a.check_out ? ` – ${timeId(a.check_out)}` : ""} · {a.method}</span><StatusBadge value={a.status} /></li>{/each}</ul>
			</section>
		{/snippet}
	</QueryView>
</div>
