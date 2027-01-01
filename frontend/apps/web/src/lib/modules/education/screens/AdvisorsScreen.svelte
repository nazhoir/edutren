<script lang="ts">
// Who advises which students (K-113): the advisor is the one who approves their study plans.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { holds } from "../../../app/data/writeAccess";
import { homeCrumb } from "../../../app/shell/sessionNav";
import { NOT_SCHEDULERS } from "../../../shared/core/timetableRoles";
import { controlClass } from "../../../shared/ui/form/control";
import {
	Banner,
	Button,
	EmptyState,
	PageHeader,
} from "../../../shared/ui/index";
import type { ClassRoster } from "./academic/classMembers";
import RosterDialog from "./academic/RosterDialog.svelte";

const {}: { code: string; viewKey: string } = $props();

interface Advisor {
	employee_id: string;
	full_name: string;
	students: number;
}

const PATH = "/students/advisors";

let advisors = $state<Advisor[]>([]);
let unassigned = $state(0);
let loading = $state(true);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let search = $state("");
let open = $state<string | null>(null);

const canSave = $derived(
	holds(session, "ACADEMIC_WRITE") &&
		!session.viewOnly("students") &&
		!NOT_SCHEDULERS.has(session.activeContext?.role_code ?? ""),
);
/** Those who already advise come first; the server sorted by name. */
const shown = $derived.by(() => {
	const needle = search.trim().toLowerCase();
	const found = advisors.filter((one) =>
		one.full_name.toLowerCase().includes(needle),
	);
	return [
		...found.filter((one) => one.students > 0),
		...found.filter((one) => one.students === 0),
	];
});

async function load() {
	error = null;
	try {
		const { data } = await session.client.apiList<{
			data: { unassigned: number; advisors: Advisor[] };
		}>(PATH);
		({ unassigned, advisors } = data);
	} catch (e) {
		error = e instanceof Error ? e.message : "Daftar dosen PA gagal dimuat.";
	} finally {
		loading = false;
	}
}
onMount(() => void load());

const students = (id: string) => `${PATH}/${encodeURIComponent(id)}/students`;
</script>

<div class="space-y-5">
	<PageHeader
		title="Dosen PA"
		description="Atur mahasiswa bimbingan tiap dosen. KRS mahasiswa hanya bisa disetujui dosen PA-nya atau ketua program studi."
		icon="users"
		crumbs={[homeCrumb(), { label: "Mahasiswa", href: "/modules/students" }, { label: "Dosen PA" }]}
	/>
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if loading}
		<LoadingState label="Memuat dosen PA…" />
	{:else if advisors.length === 0}
		<EmptyState icon="users" title="Belum ada dosen" description="Daftarkan dosen di modul Pegawai dulu, lalu atur mahasiswa bimbingannya di sini." />
	{:else}
		{#if unassigned > 0}
			<Banner tone="warning">{unassigned} mahasiswa aktif belum punya dosen PA. KRS mereka hanya bisa diajukan ke ketua program studi.</Banner>
		{/if}
		<input
			type="search"
			class="{controlClass} sm:max-w-sm"
			aria-label="Cari nama dosen"
			placeholder="Cari nama dosen…"
			bind:value={search}
		/>
		<ul class="divide-y divide-slate-100 rounded-xl border border-slate-200 bg-white">
			{#each shown as one (one.employee_id)}
				<li class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-4 py-3">
					<div class="min-w-0">
						<p class="text-sm font-medium break-words text-slate-900">{one.full_name}</p>
						<p class="text-sm text-slate-600 tabular-nums">{one.students ? `${one.students} mahasiswa bimbingan` : "Belum punya bimbingan"}</p>
					</div>
					{#if canSave}
						<Button size="sm" icon="users" label={`Atur bimbingan ${one.full_name}`} onclick={() => (open = one.employee_id)}>Atur bimbingan</Button>
					{/if}
				</li>
			{:else}
				<li class="px-4 py-6 text-center text-sm text-slate-600">Nama tidak ditemukan.</li>
			{/each}
		</ul>
		{#if !canSave}<p class="text-sm text-slate-600">Hanya bagian akademik yang dapat mengubah dosen PA.</p>{/if}
	{/if}
</div>

{#if open}
	{@const id = open}
	<RosterDialog
		group="bimbingan"
		person="mahasiswa"
		load={async () => {
			const { data } = await session.client.apiList<{ data: ClassRoster }>(students(id));
			return { ...data, class_name: `bimbingan ${data.class_name}` };
		}}
		save={(changes) =>
			session.client.apiWrite(students(id), {
				method: "PATCH",
				body: JSON.stringify(changes),
			})}
		onClose={() => (open = null)}
		onDone={(message) => {
			open = null;
			notice = message;
			void load();
		}}
	/>
{/if}
