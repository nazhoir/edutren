<script lang="ts">
// Adds or changes one row from a dialog: a child row on its parent's page, or a request on a
// portal page.
import { tick } from "svelte";
import type { Row } from "../../shared/core/index";
import { Button, confirmDialog, Dialog } from "../../shared/ui/index";
import { httpApiAdapter, isPending } from "../adapter";
import { approverRoles, pendingApprovalNotice } from "./approvalNotice";
import type { AddForm } from "./childForm";
import {
	formProblems,
	initialValues,
	toPayload,
	visibleFields,
	withChange,
} from "./form";
import { limitProblems } from "./moneyLimit";
import TypedInput from "./TypedInput.svelte";

const {
	form,
	label,
	row,
	title = `${row ? "Ubah" : "Tambah"} ${label.toLowerCase()}`,
	submitLabel = row ? "Simpan perubahan" : "Simpan",
	saved = `${label} ${row ? "diperbarui" : "ditambahkan"}.`,
	fixed = {},
	onSaved,
	onClose,
}: {
	form: AddForm;
	label: string;
	/** The row to change; a new one is added without it. */
	row?: Row;
	title?: string;
	submitLabel?: string;
	/** Message after the row is saved. */
	saved?: string;
	/** Values sent along without asking, e.g. the parent on screen. */
	fixed?: Record<string, unknown>;
	onSaved: (message: string) => void;
	onClose: () => void;
} = $props();

const FORM_ID = "add-row-form";
// svelte-ignore state_referenced_locally
let values = $state(initialValues([{ fields: form.fields }], row));
// svelte-ignore state_referenced_locally
let pristine = JSON.stringify(values);
let errors = $state<Record<string, string>>({});
let failure = $state<string | null>(null);
let saving = $state(false);

const shown = $derived(visibleFields(form.fields, { ...values, ...fixed }));

async function close() {
	if (saving) return;
	if (
		JSON.stringify(values) !== pristine &&
		!(await confirmDialog({
			title: "Buang isian?",
			message: "Data yang sudah Anda ketik belum disimpan.",
			confirmLabel: "Buang isian",
			cancelLabel: "Lanjut mengisi",
		}))
	)
		return;
	onClose();
}

async function showFirstProblem() {
	await tick();
	document
		.querySelector<HTMLElement>(`#${FORM_ID} [aria-invalid='true']`)
		?.focus();
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	failure = null;
	errors = {
		...(await limitProblems(shown, { ...values, ...fixed })),
		...formProblems(shown, values, row),
	};
	if (Object.keys(errors).length > 0) {
		failure = "Perbaiki isian yang ditandai.";
		void showFirstProblem();
		return;
	}
	saving = true;
	try {
		const body = { ...toPayload(shown, values), ...fixed };
		const result = form.send
			? await form.send(body)
			: row
				? await httpApiAdapter.updateRow(form.view, String(row.id), body)
				: await httpApiAdapter.createRow(form.view, body);
		onSaved(
			isPending(result)
				? pendingApprovalNotice(approverRoles(result.request))
				: saved,
		);
	} catch (e) {
		errors = (e as { fieldErrors?: Record<string, string> }).fieldErrors ?? {};
		failure = e instanceof Error ? e.message : "Data belum tersimpan.";
		void showFirstProblem();
	} finally {
		saving = false;
	}
}
</script>

<Dialog open size="lg" {title} onClose={() => void close()}>
	<form id={FORM_ID} onsubmit={save} novalidate>
		{#if failure}
			<p class="mb-4 rounded-md border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-800" role="alert">{failure}</p>
		{/if}
		<div class="grid gap-4 sm:grid-cols-2">
			{#each shown as field (field.name)}
				<TypedInput
					{field}
					idPrefix="add"
					value={values[field.name]}
					values={{ ...values, ...fixed }}
					error={errors[field.name]}
					isNew={!row}
					onChange={(value, auto) => {
						const untouched = JSON.stringify(values) === pristine;
						values = withChange(form.fields, values, field.name, value, !row);
						if (auto && untouched) pristine = JSON.stringify(values);
						const { [field.name]: _, ...rest } = errors;
						errors = rest;
					}}
				/>
			{/each}
		</div>
	</form>
	{#snippet footer()}
		<Button disabled={saving} onclick={() => void close()}>Batal</Button>
		<Button
			variant="primary"
			loading={saving}
			onclick={() => (document.getElementById(FORM_ID) as HTMLFormElement | null)?.requestSubmit()}
		>{submitLabel}</Button>
	{/snippet}
</Dialog>
