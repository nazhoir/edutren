<script lang="ts">
// Which outside accounts may sign in to this workspace (`/api/v1/sso/upstreams`).
import { onMount } from "svelte";
import { session } from "#lib";
import { controlClass } from "../../shared/ui/form/control";
import { Banner, Button, StatusBadge } from "../../shared/ui/index";

interface Provider {
	provider: string;
	label: string;
	allowed_domains: string[];
	auto_provision: boolean;
	is_enabled: boolean;
	default_role_code: string | null;
	configured: boolean;
	callback_url: string;
}
interface Draft extends Provider {
	domains: string;
	role: string;
}

let drafts = $state<Draft[]>([]);
let loading = $state(true);
let busy = $state<string | null>(null);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);

const atFoundation = $derived(session.activeContext?.scope_type === "FOUNDATION");
const roles = $derived([
	{ value: "TEACHER", label: "Guru" },
	{ value: "STAFF", label: "Staf" },
	...(atFoundation
		? []
		: [
				{ value: "STUDENT", label: "Peserta didik" },
				{ value: "GUARDIAN", label: "Wali" },
			]),
]);

const toDraft = (item: Provider): Draft => ({
	...item,
	domains: item.allowed_domains.join(", "),
	role: item.default_role_code ?? "",
});

async function load() {
	loading = true;
	error = null;
	try {
		const { data } = await session.client.apiWrite<Provider[]>("/sso/upstreams", {
			method: "GET",
		});
		drafts = data.map(toDraft);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat penyedia akun.";
	} finally {
		loading = false;
	}
}

async function save(draft: Draft) {
	busy = draft.provider;
	error = null;
	notice = null;
	try {
		const { data } = await session.client.apiWrite<Provider>(
			`/sso/upstreams/${draft.provider}`,
			{
				method: "PUT",
				body: JSON.stringify({
					is_enabled: draft.is_enabled,
					auto_provision: draft.auto_provision,
					allowed_domains: draft.domains.split(/[\s,;]+/).filter(Boolean),
					default_role_code: draft.auto_provision ? draft.role : "",
				}),
			},
		);
		drafts = drafts.map((item) =>
			item.provider === data.provider ? toDraft(data) : item,
		);
		notice = data.is_enabled
			? `${data.label} menyala. Tombolnya tampil di halaman masuk.`
			: `${data.label} dimatikan.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan penyedia akun.";
	} finally {
		busy = null;
	}
}

onMount(() => void load());
</script>

<section class="rounded-lg border border-slate-200 bg-white p-5">
	<h2 class="text-sm font-semibold text-slate-900">Masuk dengan akun luar</h2>
	<p class="mt-1 text-xs text-slate-500">
		Pengguna dapat masuk memakai akun yang sudah mereka punya. Akun dicocokkan lewat alamat email.
	</p>
	{#if notice}<div class="mt-3"><Banner tone="success">{notice}</Banner></div>{/if}
	{#if error}<div class="mt-3"><Banner tone="danger">{error}</Banner></div>{/if}
	{#if loading}
		<p class="py-6 text-sm text-slate-500">Memuat penyedia akun…</p>
	{/if}
	{#each drafts as draft (draft.provider)}
		<form
			class="mt-4 space-y-3 border-t border-slate-100 pt-4"
			onsubmit={(event) => {
				event.preventDefault();
				void save(draft);
			}}
		>
			<div class="flex flex-wrap items-center justify-between gap-2">
				<h3 class="text-sm font-medium text-slate-900">{draft.label}</h3>
				<StatusBadge
					value={draft.configured}
					tone={draft.configured ? "success" : "neutral"}
					label={draft.configured ? "Siap dipakai" : "Belum disiapkan operator"}
				/>
			</div>
			{#if !draft.configured}
				<p class="text-xs text-slate-600">
					{#if draft.provider === "EDUTREN"}
						Superadmin perlu mengisi Client ID dan Client secret di
						<a class="font-medium text-teal-800 underline-offset-2 hover:underline" href="/server">Server</a>.
					{:else}
						Operator server perlu mengisi <code>EDUTREN_SSO_{draft.provider}_CLIENT_ID</code> dan
						<code>EDUTREN_SSO_{draft.provider}_CLIENT_SECRET</code>, lalu mendaftarkan alamat kembali
						<code class="break-all">{draft.callback_url}</code>.
					{/if}
					Tombol masuk baru tampil setelah itu.
				</p>
			{/if}
			<label class="flex min-h-11 items-center gap-3 text-sm text-slate-900">
				<input type="checkbox" bind:checked={draft.is_enabled} class="size-4 shrink-0 accent-teal-700" />
				Izinkan masuk dengan {draft.label}
			</label>
			{#if draft.is_enabled}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-900">Domain email yang diizinkan</span>
					<input class={controlClass} bind:value={draft.domains} placeholder="sekolah.sch.id" />
					<span class="mt-1 block text-xs text-slate-500">Pisahkan dengan koma. Kosong berarti semua domain.</span>
				</label>
				<label class="flex min-h-11 items-center gap-3 text-sm text-slate-900">
					<input type="checkbox" bind:checked={draft.auto_provision} class="size-4 shrink-0 accent-teal-700" />
					Buat akun baru otomatis bila email belum terdaftar
				</label>
				{#if draft.auto_provision}
					<label class="block text-sm">
						<span class="mb-1 block font-medium text-slate-900">Peran untuk akun baru</span>
						<select class={controlClass} bind:value={draft.role}>
							<option value="">Tanpa peran, admin yang menetapkan</option>
							{#each roles as role (role.value)}
								<option value={role.value}>{role.label}</option>
							{/each}
						</select>
					</label>
					{#if !draft.domains.trim()}
						<Banner tone="warning">
							Tanpa batas domain, siapa pun yang punya akun {draft.label} dapat membuat akun di sini.
						</Banner>
					{/if}
				{/if}
			{/if}
			<Button type="submit" loading={busy === draft.provider}>Simpan</Button>
		</form>
	{/each}
</section>
