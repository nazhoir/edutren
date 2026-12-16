<script lang="ts">
	// Nomor induk: NIY (satu orang satu nomor di yayasan, tetap saat pindah lembaga) dan nomor induk
	// lembaga (NIS/NIM/nomor santri/nomor peserta/nomor pegawai) + format penomoran per lembaga.
	import { maskNik } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { ensureFoundationNumber, nextNumber, renderPattern } from "../../data/domain";
	import { ALL_UNITS, FOUNDATION, UNITS, unitInfo, unitName } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	const TOKENS: [string, string][] = [
		["{SEQ:4}", "nomor urut 4 digit (ganti angka untuk panjang lain)"],
		["{TAHUN}", "tahun berjalan"],
		["{TAHUN_MASUK}", "tahun masuk/TMT"],
		["{YY}", "2 digit tahun masuk"],
		["{TAHUN_HIJRIAH}", "tahun hijriah berjalan"],
		["{BULAN_ROMAWI}", "bulan dalam angka Romawi"],
		["{KLASIFIKASI}", "kode klasifikasi arsip (surat)"],
		["{KODE_PRODI}", "kode prodi (NIM)"],
		["{PROGRAM}", "kode program kursus"],
	];

	let editing = $state<Row | null>(null);
	let form = $state({ pattern: "", reset_period: "YEARLY", next_value: 1 });
	let formError = $state("");
	let lookup = $state("");

	const unit = $derived(demo.activeUnitId);
	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Pengaturan penomoran memerlukan izin MANAGE.");
		return db.where("core_number_formats", (f) => f.scope_id === FOUNDATION.id || unit === ALL_UNITS || f.scope_id === unit);
	});
	const persons = $derived(new Set([...db.all("mod_students"), ...db.all("mod_employees")].map((r) => String(r.person_id))));
	const withoutNiy = $derived(db.where("core_persons", (p) => persons.has(p.id) && !p.foundation_number));
	const studentsWithout = $derived(db.where("mod_students", (s) => (unit === ALL_UNITS || s.scope_id === unit) && s.status === "ACTIVE" && !s.nis));
	const employeesWithout = $derived(db.where("mod_employees", (e) => (unit === ALL_UNITS || e.scope_id === unit) && e.status === "ACTIVE" && !e.member_number));
	const found = $derived.by(() => {
		const term = lookup.trim().toLowerCase();
		if (term.length < 3) return [];
		return db.where("core_persons", (p) => persons.has(p.id) && `${String(p.full_name)} ${String(p.nik)} ${String(p.foundation_number ?? "")}`.toLowerCase().includes(term)).slice(0, 5);
	});

	function open(row: Row) {
		editing = row;
		form = { pattern: String(row.pattern), reset_period: String(row.reset_period), next_value: Number(row.next_value) };
		formError = "";
	}

	async function save() {
		if (!/\{SEQ(:\d)?\}/.test(form.pattern)) {
			formError = "Pola wajib memuat {SEQ} atau {SEQ:n} agar nomor unik (PATTERN_WITHOUT_SEQUENCE).";
			return;
		}
		if (form.next_value < 1) {
			formError = "Nomor urut berikutnya minimal 1.";
			return;
		}
		const row = editing;
		if (!row) return;
		const res = await perform(() => db.update("core_number_formats", row.id, { pattern: form.pattern, reset_period: form.reset_period, next_value: Number(form.next_value) }), { success: "Format penomoran disimpan; nomor berikutnya memakai pola baru." });
		if (res.ok) editing = null;
	}

	async function issueNiy() {
		await perform(() => {
			for (const p of withoutNiy) ensureFoundationNumber(p.id);
		}, { success: `${withoutNiy.length} NIY diterbitkan.` });
	}

	async function issueMembers() {
		await perform(() => {
			for (const s of studentsWithout) db.update("mod_students", s.id, { nis: nextNumber(String(s.scope_id), "STUDENT", {}) });
			for (const e of employeesWithout) db.update("mod_employees", e.id, { member_number: nextNumber(String(e.scope_id), "EMPLOYEE", {}) });
		}, { success: "Nomor induk lembaga diterbitkan." });
	}

	function enrolments(personId: string): Row[] {
		return [...db.where("mod_students", (s) => s.person_id === personId), ...db.where("mod_employees", (e) => e.person_id === personId)];
	}
</script>

<PageHeader title="Nomor induk & penomoran" description="NIY berlaku untuk satu orang di seluruh yayasan dan tidak berubah saat pindah lembaga; nomor induk lembaga terbit per lembaga sesuai formatnya." icon="hash" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Nomor induk" }]} />

<div class="mb-4 grid gap-3 sm:grid-cols-3">
	<StatCard label="Orang tanpa NIY" value={String(withoutNiy.length)} icon="user" tone={withoutNiy.length ? "warning" : "success"} hint="Peserta didik & pegawai di yayasan" />
	<StatCard label="Peserta didik tanpa nomor induk" value={String(studentsWithout.length)} icon="graduation" tone={studentsWithout.length ? "warning" : "success"} hint={unit === ALL_UNITS ? "Semua lembaga" : unitName(unit)} />
	<StatCard label="Pegawai tanpa nomor induk" value={String(employeesWithout.length)} icon="users" tone={employeesWithout.length ? "warning" : "success"} hint="Pegawai aktif (SK terbit)" />
</div>
{#if withoutNiy.length || studentsWithout.length || employeesWithout.length}
	<div class="mb-4"><Banner tone="warning" title="Ada data belum bernomor">
		<div class="mt-2 flex flex-wrap gap-2">
			{#if withoutNiy.length}<Button size="sm" variant="primary" icon="hash" onclick={issueNiy}>Terbitkan {withoutNiy.length} NIY</Button>{/if}
			{#if studentsWithout.length || employeesWithout.length}<Button size="sm" icon="hash" onclick={issueMembers}>Terbitkan {studentsWithout.length + employeesWithout.length} nomor induk lembaga</Button>{/if}
		</div>
	</Banner></div>
{/if}

<section class="mb-6" aria-labelledby="fmt-title">
	<h2 id="fmt-title" class="mb-2 text-sm font-semibold text-slate-900">Format penomoran {unit === ALL_UNITS ? "semua lembaga" : unitName(unit)}</h2>
	<QueryView {query} skeleton="table" emptyTitle="Belum ada format" emptyDescription="Format penomoran dibuat saat lembaga dipasang.">
		{#snippet children(formats)}
			<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
				<table class="w-full min-w-[720px] text-sm">
					<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Lembaga</th><th class="px-3 py-2">Untuk</th><th class="px-3 py-2">Pola</th><th class="px-3 py-2">Contoh nomor berikutnya</th><th class="px-3 py-2">Reset</th><th class="px-3 py-2"><span class="sr-only">Aksi</span></th></tr></thead>
					<tbody>
						{#each formats as f (f.id)}
							<tr class="border-t border-slate-100">
								<td class="px-3 py-2 text-xs">{f.scope_id === FOUNDATION.id ? "Yayasan" : (unitInfo(String(f.scope_id))?.short ?? "")}</td>
								<td class="px-3 py-2">{enumLabel(f.subject)}<span class="block text-xs text-slate-500">{f.description}</span></td>
								<td class="px-3 py-2 font-mono text-xs break-all">{f.pattern}</td>
								<td class="px-3 py-2 font-mono text-xs font-semibold text-teal-900">{renderPattern(String(f.pattern), Number(f.next_value), {}, Number(f.padding ?? 4))}</td>
								<td class="px-3 py-2 text-xs">{enumLabel(f.reset_period)}</td>
								<td class="px-3 py-2 text-right"><Button size="sm" variant="ghost" icon="edit" onclick={() => open(f)} label="Ubah format {enumLabel(f.subject)}">Ubah</Button></td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/snippet}
	</QueryView>
</section>

<section aria-labelledby="lookup-title" class="rounded-lg border border-slate-200 bg-white p-4">
	<h2 id="lookup-title" class="text-sm font-semibold text-slate-900">Telusuri satu orang di semua lembaga</h2>
	<p class="text-xs text-slate-500">Ketik nama, NIK, atau NIY (min. 3 karakter). Contoh: “Rizky” atau “Ahmad Fauzi”.</p>
	<div class="relative mt-2"><Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" /><input type="search" bind:value={lookup} aria-label="Cari orang" class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 text-sm" placeholder="Nama, NIK, atau NIY" /></div>
	{#each found as p (p.id)}
		<div class="mt-3 rounded-md border border-slate-200 p-3">
			<p class="flex flex-wrap items-center gap-2 text-sm font-semibold text-slate-900">{p.full_name}<span class="rounded bg-teal-50 px-1.5 py-0.5 font-mono text-xs text-teal-900">{p.foundation_number ?? "NIY belum terbit"}</span><span class="text-xs font-normal text-slate-500">NIK {maskNik(p.nik)}</span></p>
			<ul class="mt-2 grid gap-2 sm:grid-cols-2">
				{#each enrolments(p.id) as e (e.id)}
					<li class="flex min-w-0 items-center gap-2 rounded bg-slate-50 px-2 py-1.5 text-xs">
						<Icon name={"nis" in e && e.nis !== undefined ? "graduation" : "briefcase"} size={14} class="text-slate-500" />
						<span class="min-w-0 flex-1"><span class="block truncate font-medium">{unitName(e.scope_id)}</span><span class="block truncate text-slate-500">{String(e.position ?? e.grade ?? "")} · {String(e.nis ?? e.member_number ?? "—")}</span></span>
						<StatusBadge value={e.status} />
					</li>
				{/each}
			</ul>
		</div>
	{/each}
	{#if lookup.trim().length >= 3 && found.length === 0}<p class="mt-3 text-sm text-slate-600">Tidak ada orang yang cocok.</p>{/if}
</section>

<Dialog open={!!editing} title="Ubah format {editing ? enumLabel(editing.subject) : ''}" description={editing ? (editing.scope_id === FOUNDATION.id ? FOUNDATION.name : unitName(editing.scope_id)) : ""} onClose={() => (editing = null)}>
	<div class="space-y-4">
		<div>
			<label class="mb-1 block text-sm font-medium" for="fmt-pattern">Pola nomor <span class="text-rose-600">*</span></label>
			<input id="fmt-pattern" bind:value={form.pattern} class="min-h-11 w-full rounded-md border px-3 font-mono text-sm {formError ? 'border-rose-400' : 'border-slate-300'}" aria-invalid={!!formError} />
			{#if formError}<p class="mt-1 text-xs text-rose-700">{formError}</p>{/if}
			<p class="mt-2 rounded bg-teal-50 px-3 py-2 font-mono text-sm text-teal-900">Pratinjau: {renderPattern(form.pattern, Number(form.next_value) || 1)}</p>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm"><span class="mb-1 block font-medium">Reset urutan</span><select bind:value={form.reset_period} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm"><option value="NEVER">Tidak pernah</option><option value="YEARLY">Tiap tahun</option><option value="MONTHLY">Tiap bulan</option></select></label>
			<label class="block text-sm"><span class="mb-1 block font-medium">Nomor urut berikutnya</span><input type="number" min="1" bind:value={form.next_value} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" /></label>
		</div>
		<details class="rounded-md border border-slate-200 p-3 text-sm"><summary class="cursor-pointer font-medium">Token yang tersedia</summary><ul class="mt-2 space-y-1 text-xs">{#each TOKENS as [token, label]}<li><button type="button" class="font-mono text-teal-800 hover:underline" onclick={() => (form.pattern = `${form.pattern}${token}`)}>{token}</button> — {label}</li>{/each}</ul></details>
		<Banner tone="info">Nomor yang sudah terbit tidak berubah. Mengubah pola hanya berlaku untuk nomor berikutnya; urutan unik dijaga per lembaga & periode (core_sequences).</Banner>
	</div>
	{#snippet footer()}<Button onclick={() => (editing = null)}>Batal</Button><Button variant="primary" onclick={save}>Simpan format</Button>{/snippet}
</Dialog>
