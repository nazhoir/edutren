<script lang="ts">
// "Masuk sebagai": an administrator opens the account of an employee, student, or guardian
// (K-122). Shown to administrators only; the server decides again.
import { EdutrenApiError, type ManagedUser } from "@edutren/api-client";
import { session } from "#lib";
import { roleByCode } from "../../shared/core/permissions";
import { Banner, Button, Dialog } from "../../shared/ui/index";
import { controlClass } from "../../shared/ui/form/control";
import { accountsToOpen, REASONS } from "./actAs";

interface Props {
	/** The roles to choose from, when the page already knows them. */
	accounts?: ManagedUser[];
	/** Else the person: their accounts are looked up, and for a student those of the guardians. */
	personId?: string;
	name: string;
	size?: "sm" | "md";
}

const { accounts, personId, name, size = "md" }: Props = $props();

let open = $state(false);
let found = $state<ManagedUser[] | null>(null);
let chosen = $state("");
let reason = $state<string>(REASONS[0]);
let otherReason = $state("");
let busy = $state(false);
let error = $state<string | null>(null);

const isAdmin = $derived(
	!session.impersonation && session.permissions.includes("MANAGE"),
);
const choices = $derived(accountsToOpen(accounts ?? found ?? [], session.userId));
const why = $derived((reason || otherReason).trim());

async function show() {
	open = true;
	error = null;
	if (!accounts && personId) {
		found = null;
		try {
			found = await session.client.listUsers({ portal: true, personId });
		} catch (err) {
			found = [];
			error = describe(err);
		}
	}
	chosen = choices.open[0]?.membership_id ?? "";
}

function describe(err: unknown): string {
	return err instanceof EdutrenApiError ? err.message : "Gagal terhubung ke server.";
}

async function start(event: SubmitEvent) {
	event.preventDefault();
	busy = true;
	error = null;
	try {
		await session.impersonate(chosen, why);
	} catch (err) {
		error = describe(err);
		busy = false;
	}
}
const uid = $props.id();
</script>

{#if isAdmin && (personId || choices.open.length > 0)}
	<Button {size} icon="eye" onclick={() => void show()}>Masuk sebagai</Button>
	<Dialog
		{open}
		title="Masuk sebagai pengguna lain"
		description="Anda melihat dan memakai Edutren persis seperti pemilik akun, tanpa perlu kata sandinya."
		onClose={() => (open = false)}
	>
		{#if error}<div class="mb-4"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if !accounts && !found}
			<p class="py-6 text-center text-sm text-slate-600" role="status">Mencari akun {name}…</p>
		{:else if choices.open.length === 0}
			<p class="text-sm text-slate-700">{choices.reason ?? `Data ${name} belum terhubung ke akun mana pun.`}</p>
			{#if !choices.reason}
				<p class="mt-2 text-sm text-slate-600">Bila akunnya sudah ada, buka akun itu di halaman Pengguna lalu pilih Hubungkan ke data orang. Bila belum ada, buat lewat Undang pengguna memakai NIK yang sama dengan datanya.</p>
			{/if}
		{:else}
			<form id="{uid}-form" class="space-y-4" onsubmit={start}>
				{#if choices.open.length === 1}
					<p class="text-sm text-slate-800">Akun yang dibuka: <strong>{choices.open[0]?.full_name}</strong>, {roleByCode(choices.open[0]?.role_code ?? "").label}.</p>
				{:else}
					<label class="block text-sm">
						<span class="mb-1 block font-medium text-slate-800">Akun yang dibuka</span>
						<select bind:value={chosen} class={controlClass}>
							{#each choices.open as account (account.membership_id)}
								<option value={account.membership_id}>{account.full_name} ({roleByCode(account.role_code).label})</option>
							{/each}
						</select>
					</label>
				{/if}
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Alasan</span>
					<select bind:value={reason} class={controlClass}>
						{#each REASONS as option (option)}<option value={option}>{option}</option>{/each}
						<option value="">Alasan lain</option>
					</select>
				</label>
				{#if !reason}
					<label class="block text-sm">
						<span class="mb-1 block font-medium text-slate-800">Tulis alasannya <span class="text-rose-600">*</span></span>
						<input bind:value={otherReason} required minlength="5" maxlength="300" class={controlClass} placeholder="Misalnya: memeriksa nilai yang tidak muncul" />
					</label>
				{/if}
				<Banner tone="info">
					<ul class="list-disc space-y-1 pl-4">
						<li>Pemilik akun menerima pemberitahuan berisi nama Anda dan alasan ini.</li>
						<li>Setiap perubahan tercatat di log audit dengan nama Anda.</li>
						<li>Yang hanya boleh dilakukan pemiliknya tetap tertutup: kata sandi, tanda tangan, persetujuan, presensi, ujian, pemungutan suara, pembayaran, dompet, dan konseling.</li>
						<li>Berakhir sendiri setelah 60 menit, atau saat Anda menekan Akhiri di bagian atas layar.</li>
					</ul>
				</Banner>
			</form>
		{/if}
		{#snippet footer()}
			<Button onclick={() => (open = false)}>{choices.open.length ? "Batal" : "Tutup"}</Button>
			{#if choices.open.length}
				<Button
					variant="primary"
					icon="eye"
					loading={busy}
					onclick={() => (document.getElementById(`${uid}-form`) as HTMLFormElement | null)?.requestSubmit()}
				>Masuk sebagai {choices.open.find((a) => a.membership_id === chosen)?.full_name ?? name}</Button>
			{/if}
		{/snippet}
	</Dialog>
{/if}
