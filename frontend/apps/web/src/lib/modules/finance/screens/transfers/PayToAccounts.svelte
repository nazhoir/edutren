<script lang="ts">
// Where to transfer to: one card per account, its number ready to copy.
import type { PayToAccount } from "@edutren/api-client";
import { Button } from "../../../../shared/ui/index";
import { spacedNumber } from "../../transfers";

interface Props {
	accounts: PayToAccount[];
	value: string;
	onPick: (id: string) => void;
}
const { accounts, value, onPick }: Props = $props();

let copied = $state<string | null>(null);
let refused = $state(false);

async function copy(account: PayToAccount) {
	try {
		await navigator.clipboard.writeText(account.account_number);
		copied = account.id;
		refused = false;
	} catch {
		refused = true;
	}
}
</script>

<fieldset>
	<legend class="mb-1.5 text-sm font-medium text-slate-800">{accounts.length > 1 ? "Pilih rekening tujuan" : "Transfer ke"}</legend>
	<ul class="space-y-2">
		{#each accounts as account (account.id)}
			<li class="flex flex-col items-start gap-x-3 gap-y-2 sm:flex-row sm:items-center rounded-lg border px-3.5 py-3 {value === account.id ? 'border-teal-600 bg-teal-50' : 'border-slate-300 bg-white'}">
				<label class="flex w-full min-w-0 cursor-pointer sm:flex-1 items-start gap-3">
					{#if accounts.length > 1}
						<input type="radio" name="pay-to" class="mt-1 accent-teal-700" value={account.id} checked={value === account.id} onchange={() => onPick(account.id)} />
					{/if}
					<span class="min-w-0">
						<span class="block text-sm font-medium text-slate-800">{account.bank_name}</span>
						<span class="block text-lg font-semibold break-all text-slate-900 tabular-nums">{spacedNumber(account.account_number)}</span>
						<span class="block text-sm break-words text-slate-700">a.n. {account.account_holder}</span>
						{#if account.note}<span class="mt-0.5 block text-xs break-words text-slate-600">{account.note}</span>{/if}
					</span>
				</label>
				<Button size="sm" icon={copied === account.id ? "check" : "copy"} onclick={() => void copy(account)}>{copied === account.id ? "Tersalin" : "Salin nomor"}</Button>
			</li>
		{/each}
	</ul>
	{#if refused}<p class="mt-1 text-xs text-slate-600" role="status">Nomor tidak bisa disalin otomatis. Salin dari teksnya.</p>{/if}
</fieldset>
