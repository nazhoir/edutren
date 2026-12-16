<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import IdCard from "../../ui/IdCard.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const template = $derived(db.get("mod_id_card_templates", row.template_id));
	const holder = $derived(db.find(row.person_id, ["mod_students", "mod_employees"]));
	const color = $derived(String((template?.front_json as Record<string, unknown> | undefined)?.warna ?? "#0F766E"));
	const versions = $derived(db.where("mod_id_cards", (c) => c.person_id === row.person_id).sort((a, b) => Number(b.card_version) - Number(a.card_version)));
</script>

<div class="space-y-4">
	<div class="flex flex-wrap gap-6 rounded-lg border border-slate-200 bg-slate-100 p-5">
		<IdCard name={String(row.holder_name)} role={holder?.table === "mod_employees" ? "Pegawai" : demo.terms.student} idNumber={holder?.table === "mod_students" ? `NIS ${String(holder.row.nis)}` : String(holder?.row.position ?? "")} {color} validUntil={row.valid_until} status={String(row.status)} />
		<IdCard name={String(row.holder_name)} role="" idNumber="" side="back" qr={String(row.qr_payload)} />
	</div>
	<section class="rounded-lg border border-slate-200 bg-white p-4">
		<h3 class="text-sm font-semibold">Riwayat versi kartu</h3>
		<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each versions as v (v.id)}<li class="flex justify-between py-2"><span>Versi {v.card_version} · UID {v.card_uid ?? "—"}</span><span class="text-xs text-slate-600">{v.status}</span></li>{/each}</ul>
	</section>
</div>
