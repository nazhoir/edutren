<script lang="ts">
// Temporary passwords that exist nowhere else once this list is closed.
import { Button } from "../../../shared/ui/index";
import { type PasswordRow, passwordCsv } from "./api";

const { rows, fileName = "kata-sandi-google" }: { rows: PasswordRow[]; fileName?: string } =
	$props();

let copied = $state<string | null>(null);
let copyFailed = $state(false);

async function copy(row: PasswordRow) {
	copyFailed = false;
	try {
		await navigator.clipboard.writeText(row.password);
		copied = row.email;
	} catch {
		copyFailed = true;
	}
}

function download() {
	// The mark in front makes Excel read the names as UTF-8.
	const url = URL.createObjectURL(
		new Blob([`\uFEFF${passwordCsv(rows)}`], { type: "text/csv;charset=utf-8" }),
	);
	const link = document.createElement("a");
	link.href = url;
	link.download = `${fileName}.csv`;
	link.click();
	setTimeout(() => URL.revokeObjectURL(url), 1000);
}
</script>

<div class="space-y-3">
	<p class="text-sm text-slate-700">
		Kata sandi ini hanya tampil sekali dan tidak disimpan Edutren. Google meminta pemilik akun menggantinya saat pertama masuk.
	</p>
	{#if rows.length > 1}
		<Button variant="primary" icon="download" onclick={download}>Unduh {rows.length} kata sandi (CSV)</Button>
	{/if}
	<ul class="max-h-80 divide-y divide-slate-200 overflow-y-auto rounded-lg border border-slate-200 bg-white">
		{#each rows as row (row.email)}
			<li class="flex flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3 text-sm">
				<span class="min-w-0 flex-1 basis-48">
					<span class="block font-medium text-slate-900">{row.full_name}</span>
					<span class="block break-all text-slate-600">{row.email}</span>
				</span>
				<code class="select-all font-mono text-base text-slate-900">{row.password}</code>
				<Button icon={copied === row.email ? "check" : "copy"} label="Salin kata sandi {row.full_name}" onclick={() => void copy(row)}>{copied === row.email ? "Disalin" : "Salin"}</Button>
			</li>
		{/each}
	</ul>
	{#if copyFailed}<p class="text-sm text-rose-700" role="alert">Peramban menolak menyalin. Pilih kata sandinya, lalu salin sendiri.</p>{/if}
</div>
