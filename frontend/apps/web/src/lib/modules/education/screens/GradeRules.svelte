<script lang="ts">
// Weight, KKTP, and remedial policy per kind of assessment: set once by the admin and used for
// every assessment teachers add afterwards (K-105).
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { holds } from "../../../app/data/writeAccess";
import { enumLabel } from "../../../shared/core/labels";
import { controlClass } from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	PageHeader,
	stackTable,
} from "../../../shared/ui/index";

const {}: { code: string; viewKey: string } = $props();

interface Rule {
	kind: string;
	weight_pct: number | null;
	kktp: number | null;
	remedial_policy: string;
	source: string;
}

const PATH = "/api/v1/academic/grade-rules";
const POLICIES = [
	{ value: "HIGHEST", label: "Nilai tertinggi" },
	{ value: "AVERAGE", label: "Rata-rata" },
	{ value: "CAPPED_KKM", label: "Paling tinggi sebesar KKTP" },
];
const SOURCES: Record<string, string> = {
	INSTITUTION: "Diatur di sini",
	FOUNDATION: "Dari yayasan",
	DEFAULT: "Bawaan",
};

let rules = $state<Rule[]>([]);
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let failed = $state<string | null>(null);
let notice = $state<string | null>(null);

const canSave = $derived(
	holds(session, "MANAGE") && !session.viewOnly("academic"),
);
const own = $derived(
	session.activeContext?.scope_type === "FOUNDATION"
		? "FOUNDATION"
		: "INSTITUTION",
);
const sourceLabel = (source: string) =>
	source === own ? SOURCES.INSTITUTION : (SOURCES[source] ?? source);

async function load() {
	loading = true;
	error = null;
	try {
		rules = await session.client.api<Rule[]>(PATH);
	} catch (e) {
		error = e instanceof Error ? e.message : "Aturan penilaian gagal dimuat.";
	} finally {
		loading = false;
	}
}

async function save(event: SubmitEvent) {
	event.preventDefault();
	saving = true;
	failed = null;
	notice = null;
	try {
		rules = await session.client.api<Rule[]>(PATH, {
			method: "PUT",
			body: JSON.stringify({
				rules: rules.map(({ kind, weight_pct, kktp, remedial_policy }) => ({
					kind,
					weight_pct: weight_pct ?? 0,
					kktp: kktp ?? null,
					remedial_policy,
				})),
			}),
		});
		notice =
			"Aturan disimpan dan dipakai untuk penilaian yang dibuat setelah ini.";
	} catch (e) {
		failed = e instanceof Error ? e.message : "Aturan gagal disimpan.";
	} finally {
		saving = false;
	}
}

onMount(load);
</script>

<div class="space-y-5">
	<PageHeader
		title="Bobot & KKTP penilaian"
		description="Diisi sekali oleh admin. Guru tidak perlu mengisi bobot dan KKTP lagi setiap membuat penilaian."
		icon="shield-check"
		crumbs={[homeCrumb(), { label: "Akademik", href: "/modules/academic" }, { label: "Bobot & KKTP penilaian" }]}
	/>
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if failed}<Banner tone="danger" onDismiss={() => (failed = null)}>{failed}</Banner>{/if}
	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat aturan…" />
	{:else}
		<form class="space-y-4" onsubmit={save}>
			<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
				<table {@attach stackTable} class="w-full min-w-2xl text-sm">
					<thead class="bg-slate-50 text-left text-slate-600">
						<tr>
							<th class="px-4 py-3 font-medium">Jenis penilaian</th>
							<th class="px-4 py-3 font-medium">Bobot (%)</th>
							<th class="px-4 py-3 font-medium">KKTP</th>
							<th class="px-4 py-3 font-medium">Nilai setelah remedial</th>
							<th class="px-4 py-3 font-medium">Asal aturan</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each rules as rule (rule.kind)}
							<tr>
								<td class="px-4 py-3 font-medium text-slate-900">{enumLabel(rule.kind)}</td>
								<td class="px-4 py-3">
									<input class="{controlClass} w-24" type="number" min="0" max="100" required disabled={!canSave} aria-label="Bobot {enumLabel(rule.kind)}" bind:value={rule.weight_pct} />
								</td>
								<td class="px-4 py-3">
									<input class="{controlClass} w-32" type="number" min="0" max="100" disabled={!canSave} placeholder="Ikut mapel" aria-label="KKTP {enumLabel(rule.kind)}" bind:value={rule.kktp} />
								</td>
								<td class="px-4 py-3">
									<select class={controlClass} disabled={!canSave} aria-label="Remedial {enumLabel(rule.kind)}" bind:value={rule.remedial_policy}>
										{#each POLICIES as policy (policy.value)}<option value={policy.value}>{policy.label}</option>{/each}
									</select>
								</td>
								<td class="px-4 py-3 text-slate-600">{sourceLabel(rule.source)}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			<ul class="list-disc space-y-1 pl-5 text-sm text-slate-600">
				<li>Bobot berlaku untuk satu jenis penilaian dan dibagi rata ke semua penilaian jenis itu. Jenis berbobot 0 tidak masuk nilai rapor.</li>
				<li>KKTP yang dikosongkan mengikuti KKTP mata pelajarannya.</li>
				<li>Penilaian yang sudah dibuat tetap memakai aturan lamanya, jadi nilai yang sudah diumumkan tidak berubah.</li>
			</ul>
			{#if canSave}
				<Button type="submit" variant="primary" loading={saving}>Simpan aturan</Button>
			{:else}
				<p class="text-sm text-slate-600">Hanya admin yang dapat mengubah aturan ini.</p>
			{/if}
		</form>
	{/if}
</div>
