<script lang="ts">
	import type { ApiError } from "../state/query.svelte";
	import Button from "./Button.svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		error: ApiError;
		onRetry?: () => void;
		compact?: boolean;
	}

	const { error, onRetry, compact = false }: Props = $props();

	const kind = $derived(
		error.code === "MODULE_NOT_ACTIVE"
			? "module"
			: error.status === 403
				? "forbidden"
				: error.status === 404
					? "notfound"
					: error.status === 0
						? "offline"
						: error.status === 409 || error.status === 422
							? "conflict"
							: "server",
	);
	const meta = $derived(
		{
			module: { icon: "box", title: "Modul belum dipasang", tone: "border-slate-300 bg-white", iconTone: "bg-slate-100 text-slate-600" },
			forbidden: { icon: "lock", title: "Akses ditolak", tone: "border-amber-200 bg-amber-50", iconTone: "bg-amber-100 text-amber-800" },
			notfound: { icon: "search", title: "Data tidak ditemukan", tone: "border-slate-300 bg-white", iconTone: "bg-slate-100 text-slate-600" },
			offline: { icon: "wifi-off", title: "Anda sedang luring", tone: "border-slate-300 bg-white", iconTone: "bg-slate-100 text-slate-600" },
			conflict: { icon: "alert", title: "Tidak dapat diproses", tone: "border-amber-200 bg-amber-50", iconTone: "bg-amber-100 text-amber-800" },
			server: { icon: "x-circle", title: "Gagal memuat data", tone: "border-rose-200 bg-rose-50", iconTone: "bg-rose-100 text-rose-700" },
		}[kind],
	);
</script>

<div class="flex flex-col items-center gap-3 rounded-lg border text-center {meta.tone} {compact ? 'p-5' : 'px-6 py-12'}" role="alert">
	<span class="grid size-12 place-items-center rounded-full {meta.iconTone}"><Icon name={meta.icon} size={22} /></span>
	<div>
		<h3 class="text-base font-semibold text-slate-900">{meta.title}</h3>
		<p class="mx-auto mt-1 max-w-lg text-sm text-slate-700">{error.message}</p>
		<p class="mt-2 font-mono text-xs text-slate-500">{error.code}{error.status ? ` · HTTP ${error.status}` : ""}{error.ruleRef ? ` · ${error.ruleRef}` : ""}</p>
	</div>
	<div class="flex flex-wrap justify-center gap-2">
		{#if kind === "module"}
			<Button href="/demo/admin/catalog" variant="primary" icon="box">Buka katalog modul</Button>
		{:else if kind === "forbidden"}
			<Button href="/demo/admin/roles" icon="shield">Lihat peran & izin</Button>
		{:else if kind === "notfound"}
			<Button icon="arrow-left" onclick={() => history.back()}>Kembali</Button>
		{/if}
		{#if onRetry && kind !== "forbidden" && kind !== "module" && kind !== "notfound"}
			<Button variant="primary" icon="refresh" onclick={onRetry}>Coba lagi</Button>
		{/if}
	</div>
</div>
