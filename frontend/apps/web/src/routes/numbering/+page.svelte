<script lang="ts">
	// Nomor induk & penomoran — selaras dengan `/demo/admin/numbering` (`lib/demo/pages/admin/Numbering.svelte`).
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { maskNik } from "../../lib/demo/core/format";
	import { enumLabel } from "../../lib/demo/core/labels";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import Dialog from "../../lib/demo/ui/Dialog.svelte";
	import EmptyState from "../../lib/demo/ui/EmptyState.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import StatCard from "../../lib/demo/ui/StatCard.svelte";
	import { session } from "#lib";

	type NumberFormat = {
		id: string;
		subject: string;
		pattern: string;
		reset_period: string;
		padding: number;
		next_value: number;
		description: string | null;
	};

	const SUBJECTS: { code: string; label: string }[] = [
		{ code: "FOUNDATION_PERSON", label: "Nomor Induk Yayasan (NIY)" },
		{ code: "STUDENT", label: "Nomor induk peserta didik (NIS/NIM)" },
		{ code: "EMPLOYEE", label: "Nomor induk pegawai" },
		{ code: "LETTER", label: "Nomor surat keluar & SK" },
		{ code: "CERTIFICATE", label: "Nomor sertifikat / piagam" },
		{ code: "TRANSFER", label: "Nomor mutasi / pindah lembaga" },
	];

	const TOKENS: [string, string][] = [
		["{SEQ:4}", "nomor urut 4 digit (ganti angka sesuai panjang)"],
		["{TAHUN}", "tahun Masehi berjalan"],
		["{TAHUN_MASUK}", "tahun masuk / TMT"],
		["{YY}", "2 digit tahun"],
		["{TAHUN_HIJRIAH}", "tahun Hijriah berjalan"],
		["{BULAN_ROMAWI}", "bulan dalam angka Romawi"],
		["{KLASIFIKASI}", "kode klasifikasi arsip surat"],
		["{KODE_PRODI}", "kode program studi (NIM)"],
		["{PROGRAM}", "kode program kursus"],
	];

	let items = $state<NumberFormat[]>([]);
	let loading = $state(true);
	let saving = $state(false);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let dialogOpen = $state(false);
	let subject = $state("STUDENT");
	let pattern = $state("{TAHUN_MASUK}{SEQ:4}");
	let resetPeriod = $state("YEARLY");
	let padding = $state(4);
	let nextValue = $state(1);
	let description = $state("");
	let previewText = $state("");
	let formError = $state("");

	let lookupNik = $state("");
	let lookupResult = $state<{ full_name: string; nik: string; birth_place: string; birth_date: string } | null>(null);
	let lookupNotFound = $state(false);

	function localRender(pat: string, seq: number, pad: number): string {
		const now = new Date();
		const year = now.getFullYear();
		const roman = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"][now.getMonth()] ?? "I";
		let out = pat
			.replaceAll("{TAHUN_MASUK}", String(year))
			.replaceAll("{TAHUN}", String(year))
			.replaceAll("{YY}", String(year % 100).padStart(2, "0"))
			.replaceAll("{TAHUN_HIJRIAH}", String(year - 578))
			.replaceAll("{BULAN_ROMAWI}", roman)
			.replaceAll("{KLASIFIKASI}", "PP.03")
			.replaceAll("{KODE_PRODI}", "101")
			.replaceAll("{PROGRAM}", "UMUM");
		out = out.replace(/\{SEQ:(\d+)\}/g, (_, w) => String(seq).padStart(Math.min(10, Math.max(1, Number(w))), "0"));
		return out.replaceAll("{SEQ}", String(seq).padStart(Math.min(10, Math.max(1, pad)), "0"));
	}

	function subjectLabel(code: string): string {
		return SUBJECTS.find((s) => s.code === code)?.label ?? enumLabel(code);
	}

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			const res = await fetch("/api/v1/number-formats", { credentials: "same-origin" });
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal memuat format penomoran.");
			items = json.data ?? [];
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat data penomoran.";
		} finally {
			loading = false;
		}
	}

	function openEdit(item?: NumberFormat) {
		formError = "";
		previewText = "";
		if (item) {
			subject = item.subject;
			pattern = item.pattern;
			resetPeriod = item.reset_period;
			padding = item.padding;
			nextValue = item.next_value;
			description = item.description ?? "";
		} else {
			subject = "STUDENT";
			pattern = "{TAHUN_MASUK}{SEQ:4}";
			resetPeriod = "YEARLY";
			padding = 4;
			nextValue = 1;
			description = "";
		}
		dialogOpen = true;
	}

	async function runPreview() {
		const res = await fetch("/api/v1/number-formats/preview", {
			method: "POST",
			credentials: "same-origin",
			headers: { "content-type": "application/json" },
			body: JSON.stringify({ pattern, seq: Number(nextValue), padding: Number(padding) }),
		});
		const json = await res.json().catch(() => ({}));
		if (res.ok) previewText = json.data?.preview ?? "";
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		formError = "";
		if (!/\{SEQ(:\d+)?\}/.test(pattern)) {
			formError = "Pola wajib memuat {SEQ} atau {SEQ:n} agar setiap nomor unik.";
			return;
		}
		if (Number(nextValue) < 1) {
			formError = "Nomor urut berikutnya minimal 1.";
			return;
		}
		saving = true;
		error = null;
		notice = null;
		try {
			const res = await fetch("/api/v1/number-formats", {
				method: "POST",
				credentials: "same-origin",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({
					subject,
					pattern: pattern.trim(),
					reset_period: resetPeriod,
					padding: Number(padding),
					next_value: Number(nextValue),
					description: description.trim() || null,
				}),
			});
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal menyimpan format penomoran.");
			dialogOpen = false;
			notice = "Format penomoran disimpan; nomor berikutnya memakai pola baru.";
			await load();
		} catch (err) {
			formError = err instanceof Error ? err.message : "Gagal menyimpan format.";
		} finally {
			saving = false;
		}
	}

	async function searchPerson(e: SubmitEvent) {
		e.preventDefault();
		lookupResult = null;
		lookupNotFound = false;
		const trimmed = lookupNik.trim();
		if (!/^\d{16}$/.test(trimmed)) return;
		const res = await fetch(`/api/v1/persons/lookup?nik=${encodeURIComponent(trimmed)}`, {
			credentials: "same-origin",
		});
		if (res.ok) {
			const json = await res.json();
			lookupResult = json.data ?? null;
			lookupNotFound = !lookupResult;
		} else {
			lookupNotFound = true;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Nomor induk &amp; penomoran · Edutren</title>
</svelte:head>

<PageHeader
	title="Nomor induk & penomoran"
	description="NIY berlaku untuk satu orang di seluruh yayasan dan tidak berubah saat pindah lembaga; nomor induk lembaga terbit per unit sesuai formatnya."
	icon="hash"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Nomor induk" }]}
>
	{#snippet actions()}
		<Button variant="primary" icon="plus" onclick={() => openEdit()}>Atur format</Button>
	{/snippet}
</PageHeader>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<div class="mb-5 grid gap-3 sm:grid-cols-3">
	<StatCard
		label="Format terdaftar"
		value={String(items.length)}
		icon="hash"
		tone="accent"
		hint={session.activeContext?.workspace_name ?? "Ruang kerja aktif"}
	/>
	<StatCard
		label="Reset tahunan"
		value={String(items.filter((i) => i.reset_period === "YEARLY").length)}
		icon="calendar"
		tone="info"
		hint="Otomatis kembali ke 1 tiap tahun"
	/>
	<StatCard
		label="Subjek didukung"
		value={String(SUBJECTS.length)}
		icon="layers"
		tone="neutral"
		hint="NIY, siswa, pegawai, surat, sertifikat, mutasi"
	/>
</div>

<section class="mb-6">
	<h2 class="mb-2 text-sm font-semibold text-slate-900">Format penomoran pada {session.activeContext?.workspace_name ?? "ruang kerja aktif"}</h2>
	{#if loading}
		<p class="py-10 text-center text-sm text-slate-500">Memuat format penomoran…</p>
	{:else if items.length === 0}
		<EmptyState icon="hash" title="Belum ada format penomoran" description="Tambahkan pola penomoran pertama untuk peserta didik, pegawai, atau persuratan.">
			{#snippet children()}
				<Button variant="primary" icon="plus" onclick={() => openEdit()}>Atur format pertama</Button>
			{/snippet}
		</EmptyState>
	{:else}
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[680px] text-sm">
				<thead class="bg-slate-50 text-left text-xs font-semibold text-slate-600 uppercase">
					<tr>
						<th class="px-3 py-2.5">Untuk</th>
						<th class="px-3 py-2.5">Pola</th>
						<th class="px-3 py-2.5">Contoh nomor berikutnya</th>
						<th class="px-3 py-2.5">Reset</th>
						<th class="px-3 py-2.5 text-right"><span class="sr-only">Aksi</span></th>
					</tr>
				</thead>
				<tbody class="divide-y divide-slate-100">
					{#each items as f (f.id)}
						<tr>
							<td class="px-3 py-2.5">
								<span class="font-medium text-slate-900">{subjectLabel(f.subject)}</span>
								{#if f.description}
									<span class="block text-xs text-slate-500">{f.description}</span>
								{/if}
							</td>
							<td class="px-3 py-2.5 font-mono text-xs text-slate-800">{f.pattern}</td>
							<td class="px-3 py-2.5 font-mono text-xs font-semibold text-teal-900">
								{localRender(f.pattern, f.next_value, f.padding)}
							</td>
							<td class="px-3 py-2.5 text-xs text-slate-600">{enumLabel(f.reset_period)}</td>
							<td class="px-3 py-2.5 text-right">
								<Button size="sm" variant="ghost" icon="edit" onclick={() => openEdit(f)}>Ubah</Button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>

<section class="rounded-lg border border-slate-200 bg-white p-4">
	<h2 class="text-sm font-semibold text-slate-900">Telusuri identitas orang berdasarkan NIK</h2>
	<p class="text-xs text-slate-500">Masukkan 16 digit NIK untuk memeriksa data orang lintas lembaga.</p>
	<form onsubmit={searchPerson} class="mt-2 flex flex-wrap gap-2">
		<div class="relative min-w-60 flex-1">
			<Icon name="search" size={16} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-slate-400" />
			<input
				type="search"
				inputmode="numeric"
				maxlength="16"
				bind:value={lookupNik}
				aria-label="Cari NIK 16 digit"
				placeholder="Masukkan 16 digit NIK…"
				class="min-h-11 w-full rounded-md border border-slate-300 py-2 pr-3 pl-9 font-mono text-sm"
			/>
		</div>
		<Button type="submit" icon="search">Periksa NIK</Button>
	</form>
	{#if lookupResult}
		<div class="mt-3 rounded-md border border-slate-200 bg-slate-50 p-3 text-sm">
			<p class="font-semibold text-slate-900">{lookupResult.full_name}</p>
			<p class="mt-0.5 text-xs text-slate-600">
				NIK {maskNik(lookupResult.nik)} · Lahir {lookupResult.birth_place}, {lookupResult.birth_date}
			</p>
		</div>
	{:else if lookupNotFound}
		<p class="mt-3 text-xs text-slate-500">NIK belum terdaftar pada basis data orang.</p>
	{/if}
</section>

<Dialog open={dialogOpen} title="Atur format penomoran" size="lg" onClose={() => (dialogOpen = false)}>
	{#if formError}
		<div class="mb-3"><Banner tone="danger">{formError}</Banner></div>
	{/if}
	<form id="number-fmt-form" onsubmit={save} class="space-y-4">
		<div class="grid gap-3 sm:grid-cols-2">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Subjek penomoran</span>
				<select bind:value={subject} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
					{#each SUBJECTS as s (s.code)}
						<option value={s.code}>{s.label}</option>
					{/each}
				</select>
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Periode reset nomor urut</span>
				<select bind:value={resetPeriod} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
					<option value="YEARLY">Setiap tahun</option>
					<option value="MONTHLY">Setiap bulan</option>
					<option value="NEVER">Tidak pernah reset</option>
				</select>
			</label>
		</div>

		<label class="block text-sm">
			<span class="mb-1 block font-medium text-slate-800">Pola bertoken</span>
			<span class="flex gap-2">
				<input
					type="text"
					bind:value={pattern}
					required
					class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm"
				/>
				<Button onclick={() => void runPreview()}>Pratinjau</Button>
			</span>
		</label>

		<div class="grid gap-3 sm:grid-cols-3">
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Panjang digit ({`{SEQ}`})</span>
				<input type="number" min="1" max="10" bind:value={padding} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Nomor urut berikutnya</span>
				<input type="number" min="1" bind:value={nextValue} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
			</label>
			<label class="block text-sm">
				<span class="mb-1 block font-medium text-slate-800">Keterangan (opsional)</span>
				<input type="text" bind:value={description} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
			</label>
		</div>

		<div class="rounded-lg bg-teal-50/70 p-3 text-xs text-teal-950">
			Contoh hasil: <code class="font-mono font-semibold">{previewText || localRender(pattern, Number(nextValue), Number(padding))}</code>
		</div>

		<div class="rounded-lg border border-slate-200 bg-slate-50 p-3">
			<p class="mb-1.5 text-xs font-semibold text-slate-700">Token yang tersedia (klik untuk menyisipkan):</p>
			<div class="flex flex-wrap gap-1.5">
				{#each TOKENS as [tok, desc] (tok)}
					<button
						type="button"
						title={desc}
						onclick={() => (pattern = `${pattern}${tok}`)}
						class="rounded border border-slate-300 bg-white px-2 py-1 font-mono text-xs text-slate-800 hover:border-teal-600"
					>
						{tok}
					</button>
				{/each}
			</div>
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={() => (dialogOpen = false)}>Batal</Button>
		<Button
			variant="primary"
			loading={saving}
			onclick={() => (document.getElementById("number-fmt-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			Simpan format
		</Button>
	{/snippet}
</Dialog>
