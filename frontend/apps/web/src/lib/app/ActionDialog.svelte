<script lang="ts">
	// Dialog aksi alur kerja: konfirmasi + isian ringkas (keputusan, status, nominal, alasan).
	// Field memakai input bertipe yang sama dengan form tambah agar tampilan seragam.
	import Dialog from "../demo/ui/Dialog.svelte";
	import Icon from "../demo/ui/Icon.svelte";
	import type { Row } from "../demo/core/types";
	import type { RowAction } from "./actions";
	import { type TypedField } from "./form";
	import Button from "../demo/ui/Button.svelte";
	import TypedInput from "./TypedInput.svelte";

	interface Props {
		action: RowAction | null;
		row: Row | null;
		title: string;
		busy?: boolean;
		error?: string | null;
		fieldErrors?: Record<string, string>;
		/** Kanal bayar yang tersedia; null = tampilkan semua opsi bawaan. */
		channels?: string[] | null;
		onSubmit: (values: Record<string, unknown>) => void;
		onClose: () => void;
	}

	const {
		action,
		row,
		title,
		busy = false,
		error = null,
		fieldErrors = {},
		channels = null,
		onSubmit,
		onClose,
	}: Props = $props();

	/** Field aksi dipetakan ke `TypedField` agar pemilih entitas/money/status tetap bertipe. */
	function toTypedField(field: RowAction["fields"][number]): TypedField {
		const options =
			field.name === "channel" && channels
				? (field.options ?? []).filter((option) => channels.includes(option.value))
				: (field.options ?? []);
		return {
			name: field.name,
			label: field.label,
			kind: field.kind,
			column: {
				name: field.name,
				sql: "",
				kind:
					field.kind === "money"
						? "money"
						: field.kind === "number"
							? "int"
							: field.kind === "date"
								? "date"
								: field.ref
									? "uuid"
									: "text",
				required: field.required,
				ref: field.ref,
			},
			required: field.required,
			readonly: false,
			hidden: false,
			options,
			ref: field.ref,
			hint: field.hint,
			placeholder: field.placeholder,
			span: field.kind === "textarea" ? 2 : 1,
		};
	}

	let values = $state<Record<string, unknown>>({});

	$effect(() => {
		if (!action || !row) return;
		const initial: Record<string, unknown> = {};
		for (const field of action.fields) {
			initial[field.name] = field.initial ? field.initial(row) : field.kind === "switch" ? false : "";
		}
		values = initial;
	});

	function submit(event: SubmitEvent) {
		event.preventDefault();
		onSubmit(values);
	}
</script>

<Dialog
	open={Boolean(action)}
	title={action?.label ?? ""}
	description={action ? `${title} — ${action.label.toLowerCase()}` : undefined}
	onClose={onClose}
>
	<form id="live-action-form" onsubmit={submit} novalidate class="space-y-4">
		{#if action?.confirm}
			<div
				class="flex gap-2 rounded-lg border px-3 py-2.5 text-sm {action.tone === 'danger'
					? 'border-rose-200 bg-rose-50 text-rose-900'
					: 'border-amber-200 bg-amber-50 text-amber-900'}"
			>
				<Icon name="alert" size={16} />
				<span>{action.confirm}</span>
			</div>
		{/if}

		{#if action?.fields.length}
			<div class="grid gap-4 sm:grid-cols-2">
				{#each action.fields as field (field.name)}
					<TypedInput
						field={toTypedField(field)}
						value={values[field.name]}
						error={fieldErrors[field.name]}
						onChange={(value) => (values = { ...values, [field.name]: value })}
						idPrefix="act"
					/>
				{/each}
			</div>
		{:else if !action?.confirm}
			<p class="text-sm text-slate-700">
				Lanjutkan aksi <strong>{action?.label}</strong> untuk data ini?
			</p>
		{/if}

		{#if error}
			<p class="flex items-center gap-1.5 text-sm font-medium text-rose-700" role="alert">
				<Icon name="alert" size={14} /> {error}
			</p>
		{/if}
	</form>

	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button
			variant={action?.tone === "danger" ? "danger" : "primary"}
			loading={busy}
			onclick={() => (document.getElementById("live-action-form") as HTMLFormElement | null)?.requestSubmit()}
		>
			{action?.label ?? "Jalankan"}
		</Button>
	{/snippet}
</Dialog>
