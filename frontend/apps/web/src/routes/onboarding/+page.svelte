<script lang="ts">
	import { goto } from "$app/navigation";
	import { PostrenApiError } from "@postren/api-client";
	import { createFoundationSchema, createInstitutionSchema } from "@postren/schemas";
	import { ErrorState } from "@postren/ui";
	import { session } from "#lib";

	let mode = $state<"INSTITUTION" | "FOUNDATION">("INSTITUTION");
	let code = $state("");
	let name = $state("");
	let category = $state<"FORMAL" | "PESANTREN" | "NON_FORMAL" | "HIGHER_ED">("FORMAL");
	let subType = $state("");
	let tokenMode = $state<"POSTREN" | "YAYASAN">("POSTREN");
	let postrenToken = $state("");
	let yayasanToken = $state("");
	let errorMessage = $state<string | null>(null);
	let submitting = $state(false);

	// Lembaga yang dibuat dari konteks Yayasan mewarisi token Yayasannya.
	const underFoundation = $derived(session.activeContext?.scope_type === "FOUNDATION");

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;
		submitting = true;

		try {
			if (mode === "FOUNDATION") {
				const parsed = createFoundationSchema.safeParse({
					code,
					name,
					postren_token: postrenToken,
				});
				if (!parsed.success) {
					errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
					return;
				}
				await session.client.createFoundation(parsed.data);
			} else {
				if (!underFoundation && !postrenToken.trim() && !yayasanToken.trim()) {
					errorMessage = "Isi token dari Postren atau token integrasi dari Yayasan.";
					return;
				}
				const parsed = createInstitutionSchema.safeParse({
					code,
					name,
					category,
					sub_type: subType || undefined,
					postren_token: tokenMode === "POSTREN" ? postrenToken : undefined,
					yayasan_token: tokenMode === "YAYASAN" ? yayasanToken : undefined,
				});
				if (!parsed.success) {
					errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
					return;
				}
				await session.client.createInstitution(parsed.data);
			}

			await session.hydrate();
			const newest = session.availableContexts[session.availableContexts.length - 1];
			if (newest) {
				await session.switchContext(newest.id);
			}
			await goto("/apps?setup=1");
		} catch (err) {
			// Sesi habis di origin ini (token disimpan per-origin): minta login ulang.
			if (err instanceof PostrenApiError && err.status === 401) {
				session.logout();
				await goto("/login");
				return;
			}
			errorMessage =
				err instanceof PostrenApiError
					? err.message
					: "Gagal membuat ruang kerja.";
		} finally {
			submitting = false;
		}
	}
</script>

<svelte:head>
	<title>Buat Ruang Kerja | Postren</title>
</svelte:head>

<div class="mx-auto max-w-xl rounded-xl border border-slate-200 bg-white p-6 md:p-8">
	<h1 class="text-xl font-bold text-slate-900">Buat Ruang Kerja Baru</h1>
	<p class="mt-1 text-sm text-slate-600">
		Pilih membuat Lembaga Mandiri (dapat dihubungkan ke Yayasan nanti) atau langsung membuat Yayasan Induk.
	</p>

	<div class="mt-5 grid grid-cols-2 gap-3" role="tablist" aria-label="Jenis Ruang Kerja">
		<button
			type="button"
			role="tab"
			aria-selected={mode === "INSTITUTION"}
			onclick={() => (mode = "INSTITUTION")}
			class="min-h-11 cursor-pointer rounded-md border px-3 py-2 text-sm font-semibold {mode === 'INSTITUTION'
				? 'border-teal-700 bg-teal-50 text-teal-900'
				: 'border-slate-300 bg-white text-slate-700'}"
		>
			Lembaga Pendidikan
		</button>
		<button
			type="button"
			role="tab"
			aria-selected={mode === "FOUNDATION"}
			onclick={() => (mode = "FOUNDATION")}
			class="min-h-11 cursor-pointer rounded-md border px-3 py-2 text-sm font-semibold {mode === 'FOUNDATION'
				? 'border-teal-700 bg-teal-50 text-teal-900'
				: 'border-slate-300 bg-white text-slate-700'}"
		>
			Yayasan Induk
		</button>
	</div>

	{#if errorMessage}
		<div class="mt-4">
			<ErrorState title="Gagal Menyimpan" message={errorMessage} />
		</div>
	{/if}

	<form onsubmit={handleSubmit} class="mt-5 space-y-4">
		<div>
			<label for="ws-code" class="block text-sm font-medium text-slate-800">
				Kode Unik ({mode === "FOUNDATION" ? "Yayasan" : "Lembaga"})
			</label>
			<input
				id="ws-code"
				type="text"
				placeholder={mode === "FOUNDATION" ? "YYS-ALHIKMAH" : "SMP-ALHIKMAH"}
				bind:value={code}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm uppercase text-slate-900 focus:border-teal-700"
			/>
		</div>

		<div>
			<label for="ws-name" class="block text-sm font-medium text-slate-800">
				Nama Resmi
			</label>
			<input
				id="ws-name"
				type="text"
				bind:value={name}
				required
				class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
			/>
		</div>

		{#if mode === "INSTITUTION"}
			<div>
				<label for="ws-category" class="block text-sm font-medium text-slate-800">
					Rumpun Lembaga Pendidikan
				</label>
				<select
					id="ws-category"
					bind:value={category}
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				>
					<option value="FORMAL">Pendidikan Formal (PAUD / TK / SD / SMP / SMA / SMK / Madrasah)</option>
					<option value="PESANTREN">Kepesantrenan &amp; Diniyah (Pondok Pesantren, Madin, TPQ, Tahfidz)</option>
					<option value="NON_FORMAL">Non-Formal &amp; Kursus (LKP, Bimbel, PKBM)</option>
					<option value="HIGHER_ED">Perguruan Tinggi &amp; Ma'had Aly (SKS / SIAKAD)</option>
				</select>
			</div>

			<div>
				<label for="ws-subtype" class="block text-sm font-medium text-slate-800">
					Sub-Tipe (Opsional)
				</label>
				<input
					id="ws-subtype"
					type="text"
					placeholder="Contoh: SMK, Pondok Modern, LKP Bahasa, STAI"
					bind:value={subType}
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>
		{/if}

		{#if mode === "FOUNDATION"}
			<div>
				<label for="ws-postren-token" class="block text-sm font-medium text-slate-800">
					Token dari Postren
				</label>
				<input
					id="ws-postren-token"
					type="text"
					bind:value={postrenToken}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-xs text-slate-900 focus:border-teal-700"
				/>
				<p class="mt-1 text-xs text-slate-500">
					Wajib diisi. Token dicatat pada data Yayasan; verifikasi keaslian menyusul.
				</p>
			</div>
		{:else if underFoundation}
			<p class="rounded-md bg-slate-50 px-3 py-2 text-xs text-slate-600">
				Lembaga ini otomatis berada di bawah Yayasan aktif, jadi tidak perlu token sendiri.
			</p>
		{:else}
			<fieldset class="space-y-2">
				<legend class="text-sm font-medium text-slate-800">Token Workspace (pilih salah satu)</legend>
				<label class="flex items-center gap-2 text-sm text-slate-700">
					<input type="radio" bind:group={tokenMode} value="POSTREN" />
					Token dari Postren
				</label>
				<label class="flex items-center gap-2 text-sm text-slate-700">
					<input type="radio" bind:group={tokenMode} value="YAYASAN" />
					Token integrasi dari Yayasan
				</label>
			</fieldset>

			{#if tokenMode === "POSTREN"}
				<div>
					<label for="ws-postren-token" class="block text-sm font-medium text-slate-800">
						Token dari Postren
					</label>
					<input
						id="ws-postren-token"
						type="text"
						bind:value={postrenToken}
						required
						class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-xs text-slate-900 focus:border-teal-700"
					/>
				</div>
			{:else}
				<div>
					<label for="ws-yayasan-token" class="block text-sm font-medium text-slate-800">
						Token Integrasi Yayasan
					</label>
					<input
						id="ws-yayasan-token"
						type="text"
						bind:value={yayasanToken}
						required
						placeholder="pyr_https://yayasan.example|..."
						class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 font-mono text-xs text-slate-900 focus:border-teal-700"
					/>
					<p class="mt-1 text-xs text-slate-500">
						Minta token ini ke admin Yayasan. Instance Yayasan dicek saat Anda menyimpan.
					</p>
				</div>
			{/if}
		{/if}

		<button
			type="submit"
			disabled={submitting}
			class="min-h-11 w-full cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
		>
			{submitting ? "Membuat Ruang Kerja..." : "Buat & Aktifkan Ruang Kerja"}
		</button>
	</form>
</div>
