<script lang="ts">
	import { goto } from "$app/navigation";
	import { ContextSwitcher } from "@edutren/ui";
	import { session } from "#lib";

	async function handleSwitch(membershipId: string) {
		await session.switchContext(membershipId);
	}

	function handleLogout() {
		session.logout();
		goto("/login");
	}
</script>

<header class="border-b border-slate-200 bg-white">
	<div
		class="mx-auto flex max-w-7xl flex-col items-start gap-3 px-4 py-3 sm:flex-row sm:items-center sm:justify-between sm:gap-4 md:px-6"
	>
		<div class="flex items-center gap-3 sm:gap-6">
			<a href="/" class="text-lg font-bold tracking-tight text-teal-800">
				Edutren
			</a>
			<nav class="flex items-center gap-3 text-sm font-medium text-slate-700 sm:gap-4" aria-label="Navigasi Utama">
				<a href="/apps" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
					Apps
				</a>
				<a href="/onboarding" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
					Ruang Kerja
				</a>
				{#if session.authenticated && session.enabledModules.includes("academic")}
					<a href="/reports" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Rapor
					</a>
				{/if}
				{#if session.authenticated && session.enabledModules.some((code) => ["payroll", "accounting", "pddikti_connector"].includes(code))}
					<a href="/operations" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Operasional
					</a>
				{/if}
				{#if session.authenticated && session.isSuperadmin}
					<a href="/server" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Server
					</a>
				{/if}
				{#if session.authenticated && (session.isSuperadmin || session.activeContext?.role_code?.includes("ADMIN"))}
					<a href="/domain" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Domain
					</a>
					<a href="/users" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Pengguna
					</a>
					<a href="/roles" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Peran
					</a>
					<a href="/numbering" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Penomoran
					</a>
					<a href="/audit" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Audit
					</a>
					<a href="/settings" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Setelan
					</a>
				{/if}
				{#if session.authenticated}
					<a href="/teacher" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Guru
					</a>
					<a href="/student" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Siswa
					</a>
					<a href="/guardian" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Wali
					</a>
					<a href="/notifications" class="rounded px-2 py-1 hover:bg-slate-100 hover:text-slate-900">
						Notifikasi
					</a>
				{/if}
			</nav>
		</div>

		<div class="flex items-center gap-3">
			{#if session.authenticated}
				<ContextSwitcher
					activeContext={session.activeContext}
					contexts={session.availableContexts}
					onSwitch={handleSwitch}
				/>
				<button
					type="button"
					onclick={handleLogout}
					class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm font-medium text-slate-700 hover:bg-slate-50"
				>
					Keluar
				</button>
			{:else}
				<a
					href="/login"
					class="min-h-11 inline-flex items-center rounded-md border border-slate-300 bg-white px-3 py-1.5 text-sm font-medium text-slate-700 hover:bg-slate-50"
				>
					Masuk
				</a>
				<a
					href="/activate"
					class="min-h-11 inline-flex items-center rounded-md bg-teal-700 px-3 py-1.5 text-sm font-medium text-white hover:bg-teal-800"
				>
					Aktivasi
				</a>
			{/if}
		</div>
	</div>
</header>
