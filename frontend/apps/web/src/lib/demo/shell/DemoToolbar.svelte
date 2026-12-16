<script lang="ts">
	// Panel demo: pindah area/peran, jenis lembaga, paksa kondisi halaman, penanda kolom target, reset data.
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { availableRoles } from "../core/permissions";
	import { resetCustomRoles } from "../core/customRoles.svelte";
	import { db } from "../data/db.svelte";
	import { ALL_UNITS, UNITS, unitName } from "../data/units";
	import { demoAuth } from "../state/auth.svelte";
	import { demo, STUDENT_PERSONAS, type StudentPersona } from "../state/demo.svelte";
	import { SCENARIOS, scenarioOf } from "../state/query.svelte";
	import Icon from "../ui/Icon.svelte";

	let open = $state(false);
	// Di portal siswa/wali ponsel ada navigasi bawah (tinggi 56 px): tombol Demo naik agar tidak menutup "Lainnya".
	const portal = $derived(demo.area === "siswa" || demo.area === "wali");
	const scenario = $derived(scenarioOf());
	const roles = $derived(availableRoles(demo.active, demo.activeUnitFor("admin")).filter((r) => r.area === "admin"));
	const AREAS = [
		{ key: "admin", label: "Admin", href: "/demo/admin", icon: "settings" },
		{ key: "guru", label: "Guru", href: "/demo/teacher", icon: "school" },
		{ key: "siswa", label: "Siswa", href: "/demo/student", icon: "graduation" },
		{ key: "wali", label: "Wali", href: "/demo/guardian", icon: "users" },
		{ key: "publik", label: "Publik", href: "/demo/public", icon: "globe" },
	];

	function setScenario(value: string) {
		const url = new URL(page.url.href);
		if (value === "normal") url.searchParams.delete("kondisi");
		else url.searchParams.set("kondisi", value);
		void goto(`${url.pathname}${url.search}`, { replace: true, reset: false });
	}
</script>

<div class="fixed right-3 z-[55] print:hidden sm:right-5 {portal ? 'bottom-[4.5rem] md:bottom-5' : 'bottom-3 sm:bottom-5'}">
	{#if open}
		<div id="demo-panel" class="mb-2 w-[min(92vw,22rem)] rounded-xl border border-slate-200 bg-white p-4 text-sm shadow-2xl" role="dialog" aria-label="Panel demo">
			<div class="flex items-center justify-between">
				<p class="font-semibold text-slate-900">Panel demo</p>
				<button type="button" class="grid size-8 place-items-center rounded hover:bg-slate-100" aria-label="Tutup panel demo" onclick={() => (open = false)}><Icon name="x" size={16} /></button>
			</div>
			<p class="mt-0.5 text-xs text-slate-500">Data contoh di memori peramban; tidak ada panggilan ke server.</p>
			<div class="mt-2 flex flex-wrap items-center justify-between gap-2 rounded-md bg-slate-50 px-2.5 py-2 text-xs">
				{#if demoAuth.signedIn}
					<span class="min-w-0 truncate text-slate-600">Masuk: <strong class="text-slate-900">{demoAuth.email}</strong></span>
					<button type="button" class="rounded px-2 py-1 font-medium text-rose-800 hover:bg-rose-50" onclick={() => { demoAuth.signOut(); void goto("/demo/login"); }}>Keluar</button>
				{:else}
					<span class="text-slate-600">Belum masuk</span>
					<a href="/demo/login" class="rounded px-2 py-1 font-medium text-teal-800 hover:bg-teal-50">Masuk</a>
				{/if}
			</div>

			<p class="mt-3 mb-1 text-xs font-semibold text-slate-600 uppercase">Area</p>
			<div class="grid grid-cols-5 gap-1">
				{#each AREAS as a}
					<a href={a.href} class="flex flex-col items-center gap-1 rounded-md px-1 py-2 text-[11px] {demo.area === a.key ? 'bg-teal-700 text-white' : 'bg-slate-50 text-slate-700 hover:bg-slate-100'}" aria-current={demo.area === a.key ? "page" : undefined}><Icon name={a.icon} size={16} />{a.label}</a>
				{/each}
			</div>

			{#if demo.area === "admin"}
				<label class="mt-3 block">
					<span class="mb-1 block text-xs font-semibold text-slate-600 uppercase">Peran admin</span>
					<select class="min-h-10 w-full rounded-md border border-slate-300 bg-white px-2 text-sm" value={demo.adminRole} onchange={(e) => { demo.adminRole = (e.currentTarget as HTMLSelectElement).value; demo.persist(); }}>
						{#each roles as r}<option value={r.code}>{r.label}</option>{/each}
					</select>
					<span class="mt-1 block text-xs text-slate-500">Menu dan tombol mengikuti izin peran (ROLE_GRANTS).</span>
				</label>
			{/if}

			{#if demo.area === "admin"}
				<label class="mt-3 block">
					<span class="mb-1 block text-xs font-semibold text-slate-600 uppercase">Lembaga aktif</span>
					<select class="min-h-10 w-full rounded-md border border-slate-300 bg-white px-2 text-sm" value={demo.activeUnitFor("admin")} onchange={(e) => { demo.unitId = (e.currentTarget as HTMLSelectElement).value; demo.persist(); }}>
						<option value={ALL_UNITS}>Semua lembaga (tampilan yayasan)</option>
						{#each UNITS as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</select>
					<span class="mt-1 block text-xs text-slate-500">Data, menu, dan istilah mengikuti lembaga: {demo.terms.student} · {demo.terms.teacher} · {demo.terms.group}.</span>
				</label>
			{:else if demo.area === "guru"}
				<label class="mt-3 block">
					<span class="mb-1 block text-xs font-semibold text-slate-600 uppercase">Penugasan aktif</span>
					<select class="min-h-10 w-full rounded-md border border-slate-300 bg-white px-2 text-sm" value={demo.activeUnitFor("guru")} onchange={(e) => { demo.guruUnitId = (e.currentTarget as HTMLSelectElement).value; demo.persist(); }}>
						{#each Object.keys(db.persona.teacherEmployeeIds) as id (id)}<option value={id}>{unitName(id)}</option>{/each}
					</select>
					<span class="mt-1 block text-xs text-slate-500">Ahmad Fauzi bertugas di {Object.keys(db.persona.teacherEmployeeIds).length} lembaga; switch juga ada di bilah atas.</span>
				</label>
			{:else if demo.area === "siswa"}
				<label class="mt-3 block">
					<span class="mb-1 block text-xs font-semibold text-slate-600 uppercase">Persona peserta didik</span>
					<select class="min-h-10 w-full rounded-md border border-slate-300 bg-white px-2 text-sm" value={demo.persona} onchange={(e) => demo.setStudentPersona((e.currentTarget as HTMLSelectElement).value as StudentPersona)}>
						{#each STUDENT_PERSONAS as p (p.key)}<option value={p.key}>{p.name} — {p.label}</option>{/each}
					</select>
				</label>
				{#if (STUDENT_PERSONAS.find((p) => p.key === demo.persona)?.units.length ?? 0) > 1}
					<label class="mt-2 block">
						<span class="mb-1 block text-xs font-semibold text-slate-600 uppercase">Lembaga</span>
						<select class="min-h-10 w-full rounded-md border border-slate-300 bg-white px-2 text-sm" value={demo.activeUnitFor("siswa")} onchange={(e) => { demo.studentUnitId = (e.currentTarget as HTMLSelectElement).value; demo.persist(); }}>
							{#each STUDENT_PERSONAS.find((p) => p.key === demo.persona)?.units ?? [] as id (id)}<option value={id}>{unitName(id)}</option>{/each}
						</select>
					</label>
				{/if}
			{:else if demo.area === "wali"}
				<p class="mt-3 text-xs text-slate-500">Wali memilih anak (dan lembaganya) di bilah atas portal wali.</p>
			{/if}

			<p class="mt-3 mb-1 text-xs font-semibold text-slate-600 uppercase">Kondisi halaman ini</p>
			<div class="flex flex-wrap gap-1">
				{#each SCENARIOS as s}
					<button type="button" title={s.description} class="rounded-full px-2.5 py-1 text-xs ring-1 ring-inset {scenario === s.value ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white text-slate-700 ring-slate-300 hover:bg-slate-50'}" aria-pressed={scenario === s.value} onclick={() => setScenario(s.value)}>{s.label}</button>
				{/each}
			</div>

			<label class="mt-3 flex items-center justify-between gap-2">
				<span class="text-sm text-slate-700">Tandai kolom target (belum di DB)</span>
				<input type="checkbox" class="size-4 accent-teal-700" checked={demo.showTargets} onchange={(e) => { demo.showTargets = (e.currentTarget as HTMLInputElement).checked; demo.persist(); }} />
			</label>
			<label class="mt-2 flex items-center justify-between gap-2">
				<span class="text-sm text-slate-700">Latensi simulasi</span>
				<select class="min-h-9 rounded-md border border-slate-300 bg-white px-2 text-sm" value={String(demo.latency)} onchange={(e) => (demo.latency = Number((e.currentTarget as HTMLSelectElement).value))}>
					<option value="0">0 ms</option><option value="350">350 ms</option><option value="1200">1,2 detik</option>
				</select>
			</label>

			<div class="mt-4 flex flex-wrap gap-2 border-t border-slate-100 pt-3">
				<a href="/demo/states" class="rounded-md bg-slate-100 px-3 py-2 text-xs font-medium text-slate-800 hover:bg-slate-200">Galeri kondisi</a>
				<a href="/demo" class="rounded-md bg-slate-100 px-3 py-2 text-xs font-medium text-slate-800 hover:bg-slate-200">Pilih persona</a>
				<button type="button" class="rounded-md bg-rose-50 px-3 py-2 text-xs font-medium text-rose-800 hover:bg-rose-100" onclick={() => { db.reset(); demo.resetPreferences(); resetCustomRoles(); demo.toast("Data contoh dan preferensi dikembalikan ke awal.", "info"); }}>Reset data</button>
			</div>
		</div>
	{/if}
	<button
		type="button"
		class="ml-auto flex min-h-11 items-center gap-2 rounded-full bg-slate-900 px-4 text-sm font-medium text-white shadow-lg hover:bg-slate-800"
		aria-expanded={open}
		aria-controls="demo-panel"
		onclick={() => (open = !open)}
	>
		<Icon name="sliders" size={16} />
		Demo{#if scenario !== "normal"}<span class="rounded-full bg-amber-400 px-1.5 text-[11px] font-semibold text-slate-900">{SCENARIOS.find((s) => s.value === scenario)?.label}</span>{/if}
	</button>
</div>
