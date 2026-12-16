<script lang="ts">
	// Form tambah/ubah generik: bagian form, validasi sama dengan server, galat per field,
	// konfirmasi keluar saat ada perubahan, prefill dari URL (?<fk>=<id>), kunci saat status final.
	import { beforeNavigate, goto } from "$app/navigation";
	import { page } from "$app/state";
	import type { Row } from "../core/types";
	import { createRow, getRow, isPending, updateRow, validate } from "../data/api";
	import { titleOf } from "../data/titles";
	import { formFields } from "../modules/fields";
	import type { RegisteredModule } from "../modules/registry";
	import type { ViewConfig } from "../modules/types";
	import { demo } from "../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import ErrorState from "../ui/ErrorState.svelte";
	import FormSections from "../ui/form/FormSections.svelte";
	import PageHeader from "../ui/PageHeader.svelte";
	import QueryView from "../ui/QueryView.svelte";

	interface Props {
		module: RegisteredModule;
		view: ViewConfig;
		id?: string;
	}

	const { module, view, id }: Props = $props();
	const mode = $derived(id ? "edit" : "create");
	const sections = $derived(formFields(view, id ? "edit" : "create"));
	const base = $derived(`/demo/admin/modules/${module.code}/${view.key}`);
	const back = $derived(page.url.searchParams.get("kembali") ?? (id ? `${base}/${id}` : base));
	const canWrite = $derived(demo.canFeature(view, id ? "edit" : "create"));

	let values = $state<Record<string, unknown>>({});
	let errors = $state<Record<string, string>>({});
	let dirty = $state(false);
	let saving = $state(false);
	let initialized = $state(false);

	const query = createQuery<Row | null>(() => {
		if (!demo.isActive(module.code)) throw new ApiError(403, "MODULE_NOT_ACTIVE", `Modul ${module.label} belum dipasang.`);
		if (!canWrite) throw new ApiError(403, "PERMISSION_DENIED", `Peran ${demo.roleLabel} tidak memiliki akses ${id ? "ubah" : "tambah"} pada ${view.label.toLowerCase()}.`);
		if (view.readonly) throw new ApiError(405, "READ_ONLY", `${view.label} hanya dapat dibaca; data dibuat oleh sistem atau aksi.`);
		return id ? getRow(view.table, id) : null;
	}, { isEmpty: () => false });

	$effect(() => {
		if (initialized || query.status !== "success") return;
		const row = query.data;
		const init: Record<string, unknown> = {};
		if (row) for (const s of sections) for (const f of s.fields) init[f.name] = row[f.name];
		else {
			for (const s of sections) for (const f of s.fields) if (f.initial !== undefined) init[f.name] = f.initial;
			for (const [k, v] of page.url.searchParams) if (k !== "kembali" && k !== "kondisi") init[k] = v;
		}
		values = init;
		initialized = true;
	});

	beforeNavigate((nav) => {
		if (dirty && !saving && nav.type !== "leave" && !confirm("Perubahan belum disimpan. Tinggalkan halaman?")) nav.cancel();
	});

	function change(name: string, value: unknown) {
		values = { ...values, [name]: value };
		dirty = true;
		if (errors[name]) {
			const { [name]: _removed, ...rest } = errors;
			errors = rest;
		}
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		const local = validate(view, id && query.data ? { ...query.data, ...values } : values, id ? "edit" : "create", id);
		errors = local;
		if (Object.keys(local).length) {
			demo.toast("Periksa kembali isian form", "danger", `${Object.keys(local).length} isian perlu diperbaiki.`);
			const first = Object.keys(local)[0];
			document.getElementById(`f-${first}`)?.focus();
			return;
		}
		saving = true;
		const res = await perform(() => (id ? updateRow(view, id, values) : createRow(view, values)), { success: () => "" });
		saving = false;
		if (!res.ok) {
			if (res.error.fieldErrors) errors = res.error.fieldErrors;
			return;
		}
		dirty = false;
		if (isPending(res.value)) {
			demo.toast("Menunggu persetujuan", "info", res.value.message);
			await goto(base);
			return;
		}
		demo.toast(`${view.singular} ${id ? "diperbarui" : "disimpan"}: ${titleOf(view.table, res.value)}`, "success");
		await goto(page.url.searchParams.get("kembali") ?? `${base}/${res.value.id}`);
	}
</script>

<PageHeader
	title={mode === "create" ? (view.createLabel ?? `Tambah ${view.singular.toLowerCase()}`) : `Ubah ${view.singular.toLowerCase()}`}
	description={mode === "create" ? "Isian bertanda * wajib diisi." : query.data ? titleOf(view.table, query.data) : undefined}
	icon={view.icon ?? module.icon}
	crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label, href: base }, { label: mode === "create" ? "Baru" : "Ubah" }]}
/>

<QueryView {query} skeleton="form">
	{#snippet children(row)}
		{@const blocked = row ? (view.editBlocked?.(row) ?? null) : null}
		{#if blocked}
			<ErrorState error={new ApiError(409, "EDIT_NOT_ALLOWED", blocked)} />
		{:else}
			<form class="space-y-5 pb-24" onsubmit={submit} novalidate>
				{#if Object.keys(errors).length}
					<Banner tone="danger" title="{Object.keys(errors).length} isian perlu diperbaiki">
						<ul class="list-inside list-disc">{#each Object.entries(errors) as [k, msg]}<li><a href="#f-{k}" class="underline">{msg}</a></li>{/each}</ul>
					</Banner>
				{/if}
				{#if view.sensitive}<Banner tone="warning" icon="lock">{view.sensitive}</Banner>{/if}
				<FormSections {sections} {values} {errors} onChange={change} />
				<div class="fixed inset-x-0 bottom-0 z-30 border-t border-slate-200 bg-white/95 px-4 py-3 backdrop-blur md:static md:border-0 md:bg-transparent md:p-0">
					<div class="mx-auto flex max-w-5xl items-center justify-end gap-2">
						{#if dirty}<span class="mr-auto text-xs text-amber-700">Ada perubahan belum disimpan</span>{/if}
						<Button href={back}>Batal</Button>
						<Button type="submit" variant="primary" icon="check" loading={saving}>{mode === "create" ? "Simpan" : "Simpan perubahan"}</Button>
					</div>
				</div>
			</form>
		{/if}
	{/snippet}
</QueryView>
