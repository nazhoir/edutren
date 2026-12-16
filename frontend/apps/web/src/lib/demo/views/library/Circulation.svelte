<script lang="ts">
	// Sirkulasi: pinjam (anggota + barcode eksemplar) dan kembali (barcode → denda otomatis).
	import { addDays, DEMO_TODAY, dateId, isoDate, rupiah } from "../../core/format";
	import type { Row } from "../../core/types";
	import { runAction } from "../../data/api";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { refLabel } from "../../data/titles";
	import { actionsFor } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import EntityPicker from "../../ui/form/EntityPicker.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let tab = $state("pinjam");
	let studentId = $state<string | null>(null);
	let barcode = $state("");
	let returnCode = $state("");
	let message = $state<{ tone: "success" | "danger" | "warning"; text: string } | null>(null);
	const MAX_LOANS = 3;

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Sirkulasi memerlukan izin ACADEMIC_READ.");
		return scoped("lib_circulations", (c) => c.status !== "RETURNED").sort((a, b) => String(a.due_on).localeCompare(String(b.due_on)));
	});
	const activeLoans = $derived(studentId ? db.where("lib_circulations", (c) => c.student_id === studentId && c.status !== "RETURNED") : []);

	async function borrow() {
		message = null;
		const copy = db.first("lib_book_copies", (c) => String(c.barcode).toLowerCase() === barcode.trim().toLowerCase());
		if (!studentId) return (message = { tone: "danger", text: "Pilih anggota lebih dulu." });
		if (!copy) return (message = { tone: "danger", text: `Barcode ${barcode} tidak ditemukan (COPY_NOT_FOUND).` });
		if (copy.status !== "AVAILABLE") return (message = { tone: "danger", text: `Eksemplar berstatus ${String(copy.status)}; tidak dapat dipinjam (COPY_NOT_AVAILABLE).` });
		if (activeLoans.length >= MAX_LOANS) return (message = { tone: "warning", text: `Batas pinjam ${MAX_LOANS} buku tercapai (LOAN_LIMIT_REACHED).` });
		if (activeLoans.some((l) => l.status === "OVERDUE")) return (message = { tone: "warning", text: "Anggota masih punya pinjaman terlambat; kembalikan dulu (OVERDUE_EXISTS)." });
		const res = await perform(() => {
			db.update("lib_book_copies", copy.id, { status: "LOANED" });
			return db.insert("lib_circulations", { copy_id: copy.id, student_id: studentId, borrowed_on: isoDate(DEMO_TODAY), due_on: isoDate(addDays(DEMO_TODAY, 14)), returned_on: null, fine_amount: 0, fine_amount_minor: 0, status: "LOANED" });
		}, { success: `Dipinjam sampai ${dateId(addDays(DEMO_TODAY, 14))}.` });
		if (res.ok) barcode = "";
	}

	async function giveBack(loan?: Row) {
		message = null;
		const target = loan ?? db.first("lib_circulations", (c) => c.status !== "RETURNED" && String(db.get("lib_book_copies", c.copy_id)?.barcode).toLowerCase() === returnCode.trim().toLowerCase());
		if (!target) return (message = { tone: "danger", text: `Tidak ada pinjaman aktif untuk barcode ${returnCode}.` });
		const action = actionsFor("lib_circulations").find((a) => a.key === "return");
		if (!action) return;
		const res = await perform(() => runAction("lib_circulations", target.id, action, {}), { success: (r) => r.message });
		if (res.ok) returnCode = "";
	}
</script>

<PageHeader title={view.label} description="Pinjam maksimal {MAX_LOANS} buku selama 14 hari; denda Rp 1.000/hari keterlambatan dihitung saat kembali." icon="repeat" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<Tabs tabs={[{ key: "pinjam", label: "Pinjam" }, { key: "kembali", label: "Kembali" }]} active={tab} onChange={(k) => { tab = k; message = null; }} />

<QueryView {query} skeleton="form">
	{#snippet children(loans)}
		<div class="grid gap-4 lg:grid-cols-[1fr_24rem]">
			<section class="space-y-4 rounded-lg border border-slate-200 bg-white p-5">
				{#if tab === "pinjam"}
					<div><label class="mb-1 block text-sm font-medium" for="lc-member">Anggota ({demo.terms.student.toLowerCase()})</label><EntityPicker id="lc-member" table="mod_students" value={studentId} onChange={(v) => (studentId = v)} filter={(r) => r.status === "ACTIVE"} /></div>
					{#if studentId}<p class="text-sm text-slate-600">Pinjaman aktif: {activeLoans.length}/{MAX_LOANS}{#if activeLoans.some((l) => l.status === "OVERDUE")} · <span class="text-rose-700">ada yang terlambat</span>{/if}</p>{/if}
					<div><label class="mb-1 block text-sm font-medium" for="lc-barcode">Barcode eksemplar</label><input id="lc-barcode" bind:value={barcode} placeholder="Pindai barcode, mis. {db.first('lib_book_copies', (c) => c.status === 'AVAILABLE')?.barcode}" class="min-h-12 w-full rounded-md border border-slate-300 px-3 font-mono" onkeydown={(e) => e.key === "Enter" && borrow()} /></div>
					<Button variant="primary" icon="check" onclick={borrow} reason={demo.can("ACADEMIC_WRITE") ? null : "Peran Anda tidak dapat mencatat sirkulasi."}>Catat peminjaman</Button>
				{:else}
					<div><label class="mb-1 block text-sm font-medium" for="lc-return">Barcode eksemplar dikembalikan</label><input id="lc-return" bind:value={returnCode} placeholder="Pindai barcode" class="min-h-12 w-full rounded-md border border-slate-300 px-3 font-mono" onkeydown={(e) => e.key === "Enter" && giveBack()} /></div>
					<Button variant="primary" icon="check" onclick={() => giveBack()} reason={demo.can("ACADEMIC_WRITE") ? null : "Peran Anda tidak dapat mencatat sirkulasi."}>Catat pengembalian</Button>
				{/if}
				{#if message}<Banner tone={message.tone}>{message.text}</Banner>{/if}
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Pinjaman aktif ({loans.length})</h2>
				<ul class="mt-2 max-h-[28rem] divide-y divide-slate-100 overflow-y-auto">
					{#each loans as l (l.id)}
						{@const late = Math.max(0, Math.round((DEMO_TODAY.getTime() - new Date(`${l.due_on}T00:00:00+07:00`).getTime()) / 86_400_000))}
						<li class="py-2.5 text-sm">
							<div class="flex items-start justify-between gap-2"><span class="font-medium">{refLabel("lib_book_copies", l.copy_id).split(" · ")[1] ?? "—"}</span><StatusBadge value={l.status} /></div>
							<p class="text-xs text-slate-600">{refLabel("mod_students", l.student_id)} · jatuh tempo {dateId(l.due_on)}{#if late} · <span class="text-rose-700">terlambat {late} hari ({rupiah(late * 1_000_00)})</span>{/if}</p>
							{#if demo.can("ACADEMIC_WRITE")}<div class="mt-1"><Button size="sm" variant="subtle" onclick={() => giveBack(l)}>Kembalikan</Button></div>{/if}
						</li>
					{/each}
				</ul>
			</section>
		</div>
	{/snippet}
</QueryView>
