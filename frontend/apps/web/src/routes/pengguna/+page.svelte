<script lang="ts">
	import { PostrenApiError, type ManagedUser } from "@postren/api-client";
	import { inviteUserSchema } from "@postren/schemas";
	import { ErrorState } from "@postren/ui";
	import { session } from "#lib";

	const ROLES = [
		"INSTITUTION_ADMIN",
		"FOUNDATION_ADMIN",
		"STAFF",
		"TEACHER",
		"FINANCE",
		"PPDB_APPLICANT",
	];

	let users = $state<ManagedUser[]>([]);
	let loading = $state(true);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let fullName = $state("");
	let email = $state("");
	let roleCode = $state(ROLES[1]);
	let submitting = $state(false);
	let activationLink = $state<string | null>(null);
	let integrationToken = $state<string | null>(null);

	function describe(err: unknown): string {
		return err instanceof PostrenApiError ? err.message : "Gagal terhubung ke server.";
	}

	async function load() {
		loading = true;
		errorMessage = null;
		try {
			users = await session.client.listUsers();
		} catch (err) {
			errorMessage = describe(err);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (session.hydrated && session.authenticated) {
			void load();
		}
	});

	async function handleInvite(event: SubmitEvent) {
		event.preventDefault();
		errorMessage = null;
		notice = null;
		activationLink = null;

		const parsed = inviteUserSchema.safeParse({
			full_name: fullName,
			email,
			role_code: roleCode,
		});
		if (!parsed.success) {
			errorMessage = parsed.error.issues[0]?.message ?? "Input tidak valid.";
			return;
		}

		submitting = true;
		try {
			const res = await session.client.inviteUser(parsed.data);
			const origin = typeof window === "undefined" ? "" : window.location.origin;
			activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
			notice = `Akun ${parsed.data.email} dibuat. Kirim tautan aktivasi di bawah (berlaku 7 hari).`;
			fullName = "";
			email = "";
			await load();
		} catch (err) {
			errorMessage = describe(err);
		} finally {
			submitting = false;
		}
	}

	async function handleResend(user: ManagedUser) {
		errorMessage = null;
		notice = null;
		activationLink = null;
		try {
			const res = await session.client.reissueActivation(user.user_id);
			const origin = typeof window === "undefined" ? "" : window.location.origin;
			activationLink = `${origin}/activate?token=${encodeURIComponent(res.activation_token)}`;
			notice = `Tautan aktivasi baru untuk ${user.email ?? user.full_name}.`;
			await load();
		} catch (err) {
			errorMessage = describe(err);
		}
	}

	async function handleRole(user: ManagedUser, role: string) {
		errorMessage = null;
		notice = null;
		try {
			await session.client.updateMembershipRole(user.membership_id, role);
			notice = `Peran ${user.full_name} diubah menjadi ${role}.`;
			await load();
		} catch (err) {
			errorMessage = describe(err);
		}
	}

	async function handleIntegrationToken() {
		const foundationId = session.activeContext?.foundation_id;
		if (!foundationId) {
			errorMessage = "Token integrasi hanya tersedia pada konteks Yayasan.";
			return;
		}
		errorMessage = null;
		notice = null;
		try {
			const res = await session.client.createFoundationIntegrationToken(
				foundationId,
				typeof window === "undefined" ? undefined : window.location.origin,
			);
			integrationToken = res.token;
			notice = `Token integrasi Yayasan ${res.foundation_code} dibuat. Token sebelumnya langsung tidak berlaku.`;
		} catch (err) {
			errorMessage = describe(err);
		}
	}
</script>

<svelte:head>
	<title>Pengguna | Postren</title>
</svelte:head>

<div class="space-y-6">
	<header class="rounded-xl border border-slate-200 bg-white p-6">
		<h1 class="text-2xl font-bold tracking-tight text-slate-900">Pengguna Ruang Kerja</h1>
		<p class="mt-1 text-sm text-slate-600">
			Undang staf dengan tautan aktivasi. Akun PPDB hanya bisa memakai kanal pendaftaran sampai
			perannya dinaikkan admin.
		</p>
	</header>

	{#if errorMessage}
		<ErrorState title="Gagal Memuat Pengguna" message={errorMessage} />
	{:else if notice}
		<div class="rounded-xl border border-teal-200 bg-teal-50 p-4 text-sm text-teal-900">
			<p>{notice}</p>
			{#if activationLink}
				<code class="mt-2 block overflow-x-auto rounded bg-white px-3 py-2 font-mono text-xs">{activationLink}</code>
			{/if}
		</div>
	{/if}

	<form onsubmit={handleInvite} class="rounded-xl border border-slate-200 bg-white p-6">
		<h2 class="text-lg font-semibold text-slate-900">Undang Pengguna</h2>
		<div class="mt-4 grid gap-4 sm:grid-cols-3">
			<div>
				<label for="user-name" class="block text-sm font-medium text-slate-800">Nama Lengkap</label>
				<input
					id="user-name"
					type="text"
					bind:value={fullName}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>
			<div>
				<label for="user-email" class="block text-sm font-medium text-slate-800">Email</label>
				<input
					id="user-email"
					type="email"
					bind:value={email}
					required
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				/>
			</div>
			<div>
				<label for="user-role" class="block text-sm font-medium text-slate-800">Peran</label>
				<select
					id="user-role"
					bind:value={roleCode}
					class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900 focus:border-teal-700"
				>
					{#each ROLES as role (role)}
						<option value={role}>{role}</option>
					{/each}
				</select>
			</div>
		</div>
		<button
			type="submit"
			disabled={submitting}
			class="mt-4 min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
		>
			{submitting ? "Membuat akun…" : "Buat Akun & Tautan Aktivasi"}
		</button>
	</form>

	{#if session.activeContext?.scope_type === "FOUNDATION"}
		<section class="rounded-xl border border-slate-200 bg-white p-6">
			<h2 class="text-lg font-semibold text-slate-900">Token Integrasi Yayasan</h2>
			<p class="mt-1 text-sm text-slate-600">
				Bagikan token ini ke lembaga yang mendaftar dengan opsi "token integrasi dari Yayasan".
				Instance lembaga akan memverifikasinya ke alamat publik instance ini.
			</p>
			<button
				type="button"
				onclick={handleIntegrationToken}
				class="mt-4 min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50"
			>
				Buat / Ganti Token Integrasi
			</button>
			{#if integrationToken}
				<code
					class="mt-3 block overflow-x-auto rounded bg-slate-50 px-3 py-2 font-mono text-xs text-slate-800"
				>{integrationToken}</code>
			{/if}
		</section>
	{/if}

	<section class="rounded-xl border border-slate-200 bg-white p-6">
		<h2 class="text-lg font-semibold text-slate-900">Anggota Ruang Kerja</h2>		{#if loading}
			<p class="mt-4 text-sm text-slate-500">Memuat…</p>
		{:else if users.length === 0}
			<p class="mt-4 text-sm text-slate-500">Belum ada anggota pada ruang kerja ini.</p>
		{:else}
			<div class="mt-4 overflow-x-auto">
				<table class="min-w-full text-sm">
					<caption class="sr-only">Daftar anggota ruang kerja aktif</caption>
					<thead class="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wide text-slate-500">
						<tr>
							<th class="px-3 py-2">Nama</th>
							<th class="px-3 py-2">Email</th>
							<th class="px-3 py-2">Status</th>
							<th class="px-3 py-2">Peran</th>
							<th class="px-3 py-2">Aktivasi</th>
						</tr>
					</thead>
					<tbody>
						{#each users as user (user.membership_id)}
							<tr class="border-t border-slate-100">
								<td class="px-3 py-2 font-medium text-slate-900">{user.full_name}</td>
								<td class="px-3 py-2 text-slate-600">{user.email ?? "—"}</td>
								<td class="px-3 py-2">
									<span
										class="rounded-full px-2 py-0.5 text-xs font-semibold {user.is_active
											? 'bg-teal-50 text-teal-800'
											: 'bg-amber-50 text-amber-800'}"
									>
										{user.is_active ? "Aktif" : "Menunggu aktivasi"}
									</span>
								</td>
								<td class="px-3 py-2">
									<select
										value={user.role_code}
										onchange={(event) => handleRole(user, event.currentTarget.value)}
										class="min-h-9 rounded-md border border-slate-300 px-2 py-1 text-sm"
									>
										{#each ROLES as role (role)}
											<option value={role}>{role}</option>
										{/each}
									</select>
								</td>
								<td class="px-3 py-2">
									{#if !user.is_active}
										<button
											type="button"
											onclick={() => handleResend(user)}
											class="cursor-pointer rounded-md border border-slate-300 px-2 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-50"
										>
											Kirim ulang tautan
										</button>
									{:else}
										<span class="text-xs text-slate-400">—</span>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>
</div>
