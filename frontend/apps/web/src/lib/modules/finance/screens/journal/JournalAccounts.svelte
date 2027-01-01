<script lang="ts">
// Which ledger account every automatic journal uses. A journal whose accounts are not all chosen
// is skipped by the server, so what is missing is shown first.
import { onMount } from "svelte";
import { session } from "#lib";
import { controlClass } from "../../../../shared/ui/form/control";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
} from "../../../../shared/ui/index";
import { viewHref } from "../../../../app/viewSlugs";
import {
	type Account,
	accountChoices,
	changedKeys,
	JOURNAL_ACCOUNTS,
	type Mapping,
	missingAccounts,
} from "./journalAccounts";

const { code }: { code: string; viewKey: string } = $props();

const canWrite = $derived(
	session.mayWrite("accounting", "post", "accounting/mappings") &&
		(session.isSuperadmin || session.permissions.includes("FINANCE_WRITE")),
);

let accounts = $state<Account[]>([]);
let stored = $state<Record<string, string>>({});
let picked = $state<Record<string, string>>({});
let loading = $state(true);
let loadError = $state<string | null>(null);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let busy = $state<"standard" | "save" | null>(null);

const missing = $derived(missingAccounts(stored));
const changed = $derived(changedKeys(stored, picked));

function take(mappings: Mapping[]) {
	stored = Object.fromEntries(
		mappings.map((row) => [row.mapping_key, row.account_id]),
	);
	picked = { ...stored };
}

async function readAccounts() {
	const body = await session.client.apiList<{ data?: Account[] }>(
		"/accounting/accounts",
	);
	accounts = body.data ?? [];
}

async function load() {
	loading = true;
	loadError = null;
	try {
		const [, mappings] = await Promise.all([
			readAccounts(),
			session.client.apiList<{ data?: Mapping[] }>("/accounting/mappings"),
		]);
		take(mappings.data ?? []);
	} catch (e) {
		loadError = e instanceof Error ? e.message : "Daftar akun gagal dimuat.";
	} finally {
		loading = false;
	}
}

async function write(kind: "standard" | "save", work: () => Promise<string>) {
	busy = kind;
	error = null;
	notice = null;
	try {
		notice = await work();
	} catch (e) {
		error = e instanceof Error ? e.message : "Akun belum tersimpan.";
	} finally {
		busy = null;
	}
}

const useStandard = () =>
	write("standard", async () => {
		const reply = await session.client.apiWrite<Mapping[]>(
			"/accounting/mappings/standard",
			{ method: "POST", body: "{}" },
		);
		take(reply.data);
		await readAccounts();
		return "Akun standar dipakai. Transaksi berikutnya langsung masuk jurnal.";
	});

const save = () =>
	write("save", async () => {
		const keys = changed;
		for (const key of keys) {
			await session.client.apiWrite("/accounting/mappings", {
				method: "POST",
				body: JSON.stringify({ mapping_key: key, account_id: picked[key] }),
			});
			stored = { ...stored, [key]: picked[key] as string };
		}
		return `${keys.length} akun disimpan.`;
	});

onMount(() => void load());
</script>

<div class="space-y-4">
	<PageHeader
		title="Akun jurnal otomatis"
		description="Tagihan, toko, gaji, klaim, dan dompet menulis jurnalnya sendiri ke akun yang dipilih di sini."
		icon="link"
	>
		{#snippet actions()}
			<Button href={viewHref(code, "akun")}>Buka bagan akun</Button>
		{/snippet}
	</PageHeader>

	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	{#if loading}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat akun…</p>
	{:else if loadError}
		<Banner tone="danger" title="Daftar akun gagal dimuat">
			{loadError}
			{#snippet actions()}<Button size="sm" onclick={() => void load()}>Coba lagi</Button>{/snippet}
		</Banner>
	{:else}
		{#if missing.length > 0}
			<Banner tone="warning" title="{missing.length} akun belum dipilih">
				Transaksi yang memakai akun kosong tetap tersimpan, tetapi tidak masuk jurnal dan tidak disusulkan nanti.
				{#snippet actions()}
					{#if canWrite}<Button variant="primary" loading={busy === "standard"} disabled={busy !== null} onclick={() => void useStandard()}>Isi yang kosong dengan akun standar</Button>{/if}
				{/snippet}
			</Banner>
		{/if}

		{#if accounts.length === 0 && !canWrite}
			<EmptyState icon="book" title="Bagan akun masih kosong" description="Bendahara perlu mengisi akun lebih dulu." />
		{:else}
			<ul class="divide-y divide-slate-200 rounded-lg border border-slate-200 bg-white">
				{#each JOURNAL_ACCOUNTS as item (item.key)}
					<li class="grid gap-2 px-4 py-3 sm:grid-cols-[minmax(0,1fr)_minmax(0,20rem)] sm:items-center sm:gap-4">
						<div class="min-w-0">
							<label for="account-{item.key}" class="font-medium text-slate-900">{item.label}</label>
							<p id="account-{item.key}-use" class="text-sm text-slate-600">{item.use}</p>
						</div>
						<select
							id="account-{item.key}"
							class={controlClass}
							aria-describedby="account-{item.key}-use"
							disabled={!canWrite || busy !== null}
							value={picked[item.key] ?? ""}
							onchange={(e) => (picked = { ...picked, [item.key]: e.currentTarget.value })}
						>
							<option value="" disabled>Belum dipilih</option>
							{#each accountChoices(accounts, item, picked[item.key]) as account (account.id)}
								<option value={account.id}>{account.code} · {account.name}</option>
							{/each}
						</select>
					</li>
				{/each}
			</ul>
			{#if canWrite}
				<div class="flex flex-wrap items-center justify-end gap-3">
					<p class="text-sm text-slate-700" aria-live="polite">{changed.length > 0 ? `${changed.length} perubahan belum disimpan` : ""}</p>
					<Button disabled={changed.length === 0 || busy !== null} onclick={() => (picked = { ...stored })}>Batalkan</Button>
					<Button variant="primary" loading={busy === "save"} disabled={busy !== null} reason={changed.length === 0 ? "Belum ada perubahan" : null} onclick={() => void save()}>Simpan akun</Button>
				</div>
			{/if}
		{/if}
	{/if}
</div>
