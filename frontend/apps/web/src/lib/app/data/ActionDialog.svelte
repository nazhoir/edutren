<script lang="ts">
// Workflow action dialog: confirmation + short inputs (decision, status, amount, reason).
// Fields use the same typed inputs as the add form so the look is consistent.

import { tick } from "svelte";
import { session } from "#lib";
import type { LimitOf, Row } from "../../shared/core/index";
import { Button, Dialog, Icon } from "../../shared/ui/index";
import { ACTION_GUIDES } from "../actionGuides";
import { actionBody, askedFields, missingFields, type RowAction } from "../actions";
import { type TypedField } from "./form";
import { limitProblems } from "./moneyLimit";
import TypedInput from "./TypedInput.svelte";

interface Props {
	action: RowAction | null;
	row: Row | null;
	title: string;
	busy?: boolean;
	error?: string | null;
	fieldErrors?: Record<string, string>;
	onSubmit: (values: Record<string, unknown>) => void;
	/** An action with its own dialog saved its changes itself. */
	onDone?: (message: string) => void;
	onClose: () => void;
}

const {
	action,
	row,
	title,
	busy = false,
	error = null,
	fieldErrors = {},
	onSubmit,
	onDone,
	onClose,
}: Props = $props();

/** Ways to pay that work without a payment gateway; the rest once it says so. */
let channels = $state(["CASH", "TRANSFER"]);
$effect(() => {
	if (!action?.fields.some(({ name }) => name === "channel")) return;
	void session.client
		.getPaymentChannels()
		.then((found) => (channels = found.channels))
		.catch(() => {});
});

function limitOf({ limit }: RowAction["fields"][number]): LimitOf | undefined {
	const target = row;
	if (!limit || !target) return undefined;
	return {
		by: limit.by ?? [],
		read: (current) => limit.read(target, current),
	};
}

/** Action fields are mapped to `TypedField` so entity/money/status pickers stay typed. */
function toTypedField(field: RowAction["fields"][number]): TypedField {
	const allowed = row ? field.allowed?.(row) : undefined;
	const options = (
		field.name === "channel"
			? (field.options ?? []).filter((option) =>
					channels.includes(option.value),
				)
			: (field.options ?? [])
	).filter(({ value }) => !allowed || allowed.includes(value));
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
		endpoint: row ? field.endpoint?.(row) : undefined,
		hint:
			typeof field.hint === "function"
				? row
					? field.hint(row)
					: undefined
				: field.hint,
		limit: limitOf(field),
		placeholder: field.placeholder,
		emptyText: field.emptyText,
		accept: field.accept,
		purpose: field.purpose,
		span: ["textarea", "answers"].includes(field.kind) ? 2 : 1,
	};
}

let values = $state<Record<string, unknown>>({});

$effect(() => {
	if (!action || !row) return;
	const initial: Record<string, unknown> = {};
	for (const field of action.fields) {
		const choices =
			field.required && ["radio", "select"].includes(field.kind)
				? toTypedField(field).options
				: [];
		initial[field.name] = field.initial
			? field.initial(row)
			: field.kind === "switch"
				? false
				: // Nothing to choose between.
					choices.length === 1
					? choices[0]?.value
					: "";
	}
	values = initial;
});

/** Fields changed since the last answer; their message no longer applies. */
let edited = $state<string[]>([]);
/** Required fields left empty at the last attempt; nothing was sent then. */
let missing = $state<Record<string, string>>({});
$effect(() => {
	void fieldErrors;
	edited = [];
});
$effect(() => {
	void action;
	missing = {};
});
const guide = $derived(
	action ? ACTION_GUIDES[`${action.table}.${action.key}`] : undefined,
);
const fields = $derived(askedFields(action?.fields ?? [], values));
const problems = $derived({ ...fieldErrors, ...missing });

async function submit(event: SubmitEvent) {
	event.preventDefault();
	const empty = missingFields(fields, values);
	missing = {
		...(await limitProblems(
			fields.map((field) => ({ name: field.name, limit: limitOf(field) })),
			values,
		)),
		...empty,
	};
	edited = [];
	if (Object.keys(missing).length) {
		await tick();
		document
			.querySelector<HTMLElement>("#live-action-form [aria-invalid='true']")
			?.focus();
		return;
	}
	onSubmit(actionBody(fields, values));
}
</script>

{#if action?.dialog && row}
	{#await action.dialog() then { default: Panel }}
		<Panel {row} {onClose} onDone={(message) => (onDone ? onDone(message) : onClose())} />
	{/await}
{/if}

<Dialog
	open={Boolean(action) && !action?.dialog}
	title={action?.label ?? ""}
	description={title || undefined}
	onClose={onClose}
>
	<form id="live-action-form" onsubmit={submit} novalidate class="space-y-4">
		{#if action?.steps?.length}
			<div class="rounded-lg border border-teal-200 bg-teal-50/70 px-3.5 py-3 text-xs text-teal-950">
				<p class="font-semibold text-teal-900">Tahapan proses</p>
				<ol class="mt-1.5 list-decimal space-y-1 pl-4 leading-relaxed text-teal-900">
					{#each action.steps as step (step)}
						<li>{step}</li>
					{/each}
				</ol>
				{#if action.detailLink && row}
					<a
						href={action.detailLink.href(row)}
						class="mt-2 inline-flex min-h-10 items-center gap-1 font-semibold text-teal-800 underline hover:text-teal-950 focus-visible:outline-2 focus-visible:outline-teal-700"
					>
						<span>{action.detailLink.label}</span>
						<Icon name="external-link" size={12} />
					</a>
				{/if}
			</div>
		{/if}

		{#if guide}<p class="text-sm text-slate-700">{guide}</p>{/if}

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

		{#if Object.keys(missing).length}
			<div
				class="flex items-start gap-2 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2.5 text-sm text-rose-800"
				role="alert"
			>
				<Icon name="alert" size={16} class="mt-0.5 shrink-0 text-rose-700" />
				<span>Perbaiki isian yang ditandai.</span>
			</div>
		{:else if error}
			<div
				class="flex items-start gap-2 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2.5 text-sm text-rose-800"
				role="alert"
			>
				<Icon name="alert" size={16} class="mt-0.5 shrink-0 text-rose-700" />
				<span>{error}</span>
			</div>
		{/if}

		{#if action?.fields.length}
			<div class="grid gap-4 sm:grid-cols-2">
				{#each fields as field (field.name)}
					<TypedInput
						field={toTypedField(field)}
						{values}
						value={values[field.name]}
						error={edited.includes(field.name) ? undefined : problems[field.name]}
						isNew
						onChange={(value, auto) => {
							values = { ...values, [field.name]: value };
							if (!auto) edited = [...edited, field.name];
						}}
						idPrefix="act"
					/>
				{/each}
			</div>
		{:else if !action?.confirm && !guide}
			<p class="text-sm text-slate-700">
				Lanjutkan aksi <strong>{action?.label}</strong> untuk data ini?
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
