<script lang="ts">
// The amount and the way to pay online. Groups with one channel need no second choice.
import { rupiah } from "../../../../shared/core/format";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { StatusBadge } from "../../../../shared/ui/index";
import { grouped, type OnlineChannel } from "../../online";

interface Props {
	channels: OnlineChannel[];
	due: number;
	amount: number;
	method: string;
}
let { channels, due, amount = $bindable(), method = $bindable() }: Props = $props();

const over = $derived(amount > due || amount % 100 !== 0);
</script>

<div class="space-y-4">
	<div>
		<label class="mb-1.5 block text-sm font-medium text-slate-800" for="online-amount">Nominal dibayar</label>
		<MoneyInput id="online-amount" value={amount || null} onChange={(minor) => (amount = minor ?? 0)} invalid={over} describedBy="online-amount-note" />
		<p id="online-amount-note" class="mt-1 text-xs {over ? 'font-medium text-rose-700' : 'text-slate-600'}" aria-live="polite">
			{amount > due
				? `Melebihi sisa tagihan ${rupiah(due)}.`
				: amount % 100 !== 0
					? "Isi rupiah bulat, tanpa sen."
					: amount > 0 && amount < due
						? `Dicicil; sisa tagihan ${rupiah(due - amount)}.`
						: `Sisa tagihan ${rupiah(due)}.`}
		</p>
	</div>
	<fieldset class="space-y-3">
		<legend class="mb-1.5 text-sm font-medium text-slate-800">Cara bayar</legend>
		{#each grouped(channels) as group (group.code)}
			<div>
				<p class="text-sm font-medium text-slate-900">{group.label} <span class="font-normal text-slate-600">· {group.hint}</span></p>
				<ul class="mt-1.5 grid gap-2 sm:grid-cols-2">
					{#each group.channels as channel (channel.method)}
						<li>
							<label class="flex min-h-11 cursor-pointer items-center gap-3 rounded-lg border px-3 py-2 text-sm text-slate-900 has-focus-visible:ring-2 has-focus-visible:ring-teal-600 {method === channel.method ? 'border-teal-600 bg-teal-50' : 'border-slate-300 bg-white hover:bg-slate-50'}">
								<input type="radio" name="online-method" class="size-4 shrink-0 accent-teal-700" value={channel.method} bind:group={method} />
								<span class="min-w-0 flex-1 break-words">{channel.label}</span>
								{#if channel.test}<StatusBadge value="TEST" tone="warning" label="Uji coba" />{/if}
							</label>
						</li>
					{/each}
				</ul>
			</div>
		{/each}
	</fieldset>
</div>
