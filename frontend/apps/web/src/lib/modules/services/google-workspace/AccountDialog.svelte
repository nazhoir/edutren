<script lang="ts">
// Everything an admin can do with one Google account.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeId } from "../../../shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	confirmDialog,
	Dialog,
	StatusBadge,
} from "../../../shared/ui/index";
import {
	type Account,
	errorText,
	gws,
	KIND_LABEL,
	type PasswordRow,
	STATUS_LABEL,
	STATUS_TONE,
	unitChoices,
	unitName,
} from "./api";
import PasswordList from "./PasswordList.svelte";

interface Props {
	account: Account;
	canWrite: boolean;
	/** With a message when something changed. */
	onClose: (message?: string) => void;
}
const { account, canWrite, onClose }: Props = $props();
const api = gws(session.client);

let busy = $state<"reset" | "status" | "move" | "unlink" | null>(null);
let error = $state<string | null>(null);
let password = $state.raw<PasswordRow | null>(null);
let units = $state.raw<string[]>([]);
// svelte-ignore state_referenced_locally
let unit = $state(account.org_unit_path);
const active = $derived(account.status === "ACTIVE");

async function run(
	what: NonNullable<typeof busy>,
	fallback: string,
	act: () => Promise<void>,
) {
	busy = what;
	error = null;
	try {
		await act();
	} catch (e) {
		error = errorText(e, fallback);
	} finally {
		busy = null;
	}
}

async function reset() {
	const accepted = await confirmDialog({
		title: "Atur ulang kata sandi Google?",
		message: `Kata sandi ${account.email} yang sekarang langsung tidak berlaku. Pemiliknya diberi tahu.`,
		confirmLabel: "Atur ulang kata sandi",
		tone: "danger",
	});
	if (!accepted) return;
	await run("reset", "Kata sandi gagal diatur ulang.", async () => {
		const res = await api.reset(account.id);
		password = {
			full_name: account.full_name,
			email: account.email,
			password: res.temporary_password,
		};
	});
}

async function changeStatus() {
	if (active) {
		const accepted = await confirmDialog({
			title: `Tangguhkan akun ${account.full_name}?`,
			message:
				"Pemiliknya tidak bisa masuk ke Google sampai akun diaktifkan lagi. Email dan berkasnya tidak dihapus.",
			confirmLabel: "Tangguhkan akun",
			tone: "danger",
		});
		if (!accepted) return;
	}
	await run("status", "Status akun gagal diubah.", async () => {
		await (active ? api.suspend(account.id) : api.restore(account.id));
		onClose(
			`Akun ${account.email} ${active ? "ditangguhkan" : "aktif kembali"}.`,
		);
	});
}

const move = () =>
	run("move", "Akun gagal dipindahkan.", async () => {
		await api.move(account.id, unit);
		onClose(`Akun ${account.email} dipindahkan ke ${unitName(unit)}.`);
	});

async function unlink() {
	const accepted = await confirmDialog({
		title: "Lepas akun dari Edutren?",
		message: `${account.email} tetap ada dan tetap berjalan di Google, hanya tidak lagi dikelola dari Edutren.`,
		confirmLabel: "Lepas akun",
		tone: "danger",
	});
	if (!accepted) return;
	await run("unlink", "Akun gagal dilepas.", async () => {
		await api.unlink(account.id);
		onClose(`Akun ${account.email} dilepas dari Edutren.`);
	});
}

onMount(async () => {
	if (!canWrite) return;
	units = await api
		.orgUnits()
		.then((found) => unitChoices(found, account.org_unit_path))
		.catch(() => [account.org_unit_path]);
});

const close = () =>
	onClose(password ? `Kata sandi ${account.email} diatur ulang.` : undefined);
</script>

<Dialog open title={account.full_name} description={account.email} onClose={close}>
	<div class="space-y-5">
		{#if error}<Banner tone="danger">{error}</Banner>{/if}
		{#if password}
			<PasswordList rows={[password]} />
		{:else}
			<dl class="grid grid-cols-2 gap-x-4 gap-y-3 text-sm">
				<div><dt class="text-slate-600">Pemilik</dt><dd class="font-medium text-slate-900">{[KIND_LABEL[account.kind], account.unit].filter(Boolean).join(", ")}</dd></div>
				<div><dt class="text-slate-600">Status</dt><dd class="mt-0.5"><StatusBadge value={account.status} tone={STATUS_TONE[account.status]} label={STATUS_LABEL[account.status]} /></dd></div>
				{#if account.number}<div><dt class="text-slate-600">Nomor induk</dt><dd class="font-medium text-slate-900">{account.number}</dd></div>{/if}
				<div><dt class="text-slate-600">Kata sandi terakhir diatur ulang</dt><dd class="font-medium text-slate-900">{account.password_reset_at ? dateTimeId(account.password_reset_at) : "Belum pernah dari Edutren"}</dd></div>
			</dl>
			{#if !account.password_issued}
				<Banner tone="info">Pemilik akun belum mengambil kata sandi pertamanya. Mereka bisa mengambilnya sendiri di Profil, bagian Akun Google.</Banner>
			{/if}
			{#if canWrite}
				<div class="flex flex-wrap gap-2">
					<Button variant="primary" icon="key" loading={busy === "reset"} reason={active ? null : "Aktifkan akun dulu"} onclick={() => void reset()}>Atur ulang kata sandi</Button>
					<Button variant={active ? "danger" : "secondary"} loading={busy === "status"} onclick={() => void changeStatus()}>{active ? "Tangguhkan" : "Aktifkan lagi"}</Button>
				</div>
				<div class="flex flex-wrap items-end gap-2 border-t border-slate-200 pt-4">
					<label class="{fieldLabelClass} min-w-0 flex-1 basis-56">
						<span class={fieldLabelTextClass}>Unit organisasi</span>
						<select class={controlClass} bind:value={unit}>
							{#each units.length > 0 ? units : [account.org_unit_path] as path (path)}<option value={path}>{unitName(path)}</option>{/each}
						</select>
					</label>
					<Button disabled={unit === account.org_unit_path} loading={busy === "move"} onclick={() => void move()}>Pindahkan</Button>
				</div>
			{/if}
		{/if}
	</div>
	{#snippet footer()}
		{#if canWrite && !password}
			<span class="mr-auto"><Button variant="ghost" loading={busy === "unlink"} onclick={() => void unlink()}>Lepas dari Edutren</Button></span>
		{/if}
		<Button onclick={close}>{password ? "Sudah dicatat, tutup" : "Tutup"}</Button>
	{/snippet}
</Dialog>
