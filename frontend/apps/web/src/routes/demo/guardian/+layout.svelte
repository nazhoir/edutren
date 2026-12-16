<script lang="ts">
	import { db } from "../../../lib/demo/data/db.svelte";
	import { wali } from "../../../lib/demo/pages/wali/ctx.svelte";
	import PortalShell from "../../../lib/demo/shell/PortalShell.svelte";
	import Avatar from "../../../lib/demo/ui/Avatar.svelte";

	const { children } = $props();
	const guardian = $derived(db.get("core_persons", db.persona.guardianPersonId));
	const unread = $derived(db.count("core_notifications", (n) => n.audience === "wali" && !n.read_at));
	const kids = $derived(wali.children());
	const people = $derived(new Set(kids.map((k) => String(k.person_id))).size);
	const unpaid = $derived(db.count("mod_invoices", (i) => i.student_id === wali.currentId && (i.status === "UNPAID" || i.status === "PARTIAL")));
	const pondok = $derived(wali.category === "PESANTREN");
	// Pilihan anak bisa melebihi lebar bilah atas di ponsel: pastikan anak terpilih terlihat.
	let chips = $state<HTMLDivElement | null>(null);
	$effect(() => {
		void wali.currentId;
		chips?.querySelector<HTMLElement>('[aria-checked="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
	});
	// Menu mengikuti lembaga anak terpilih: sekolah (presensi, nilai rapor, BK) atau pondok (tahfidz, ibadah, sambang, izin pulang).
	const primary = $derived(
		pondok
			? [
					{ label: "Beranda", href: "/demo/guardian", icon: "home", exact: true },
					{ label: "Tahfidz", href: "/demo/guardian/tahfidz", icon: "book" },
					{ label: "Ibadah", href: "/demo/guardian/ibadah", icon: "clipboard-check" },
					{ label: "Syahriah", href: "/demo/guardian/tagihan", icon: "receipt", badge: unpaid },
					{ label: "Uang saku", href: "/demo/guardian/dompet", icon: "wallet" },
				]
			: [
					{ label: "Beranda", href: "/demo/guardian", icon: "home", exact: true },
					{ label: "Tagihan", href: "/demo/guardian/tagihan", icon: "receipt", badge: unpaid },
					{ label: "Kehadiran", href: "/demo/guardian/kehadiran", icon: "clock" },
					{ label: "Nilai", href: "/demo/guardian/nilai", icon: "award" },
					{ label: "Dompet", href: "/demo/guardian/dompet", icon: "wallet" },
				],
	);
	const more = $derived(
		pondok
			? [
					{ label: "Izin pulang", href: "/demo/guardian/izin", icon: "door" },
					{ label: "Sambang", href: "/demo/guardian/sambang", icon: "calendar" },
					{ label: "Asrama", href: "/demo/guardian/asrama", icon: "home" },
					{ label: "Nilai diniyah", href: "/demo/guardian/nilai", icon: "award" },
					{ label: "Kedisiplinan", href: "/demo/guardian/kesiswaan", icon: "flag" },
					{ label: "Ajuan surat", href: "/demo/guardian/surat", icon: "file-text" },
					{ label: "Pengumuman", href: "/demo/guardian/pengumuman", icon: "megaphone" },
				]
			: [
					{ label: "Izin", href: "/demo/guardian/izin", icon: "door" },
					{ label: "Konseling", href: "/demo/guardian/bk", icon: "heart" },
					{ label: "Kesiswaan", href: "/demo/guardian/kesiswaan", icon: "flag" },
					{ label: "Ajuan surat", href: "/demo/guardian/surat", icon: "file-text" },
					{ label: "Pengumuman", href: "/demo/guardian/pengumuman", icon: "megaphone" },
				],
	);
</script>

<svelte:head><title>Portal wali · Edutren (demo)</title></svelte:head>

<PortalShell areaLabel="Portal wali" {primary} {more} user={{ name: String(guardian?.full_name ?? "Wali"), sub: `Wali dari ${people} anak · ${kids.length} pendaftaran` }} profileHref="/demo/guardian/profil" notificationsHref="/demo/guardian/notifikasi" notificationCount={unread}>
	{#snippet topExtra()}
		<div bind:this={chips} class="flex items-center gap-1 overflow-x-auto" role="radiogroup" aria-label="Pilih anak dan lembaga">
			{#each kids as k (k.id)}
				{@const on = wali.currentId === k.id}
				<button type="button" role="radio" aria-checked={on} title="{k.full_name} · {wali.unitShort(k)}" class="flex min-h-9 shrink-0 items-center gap-1.5 rounded-full py-0.5 pr-3 pl-0.5 text-sm {on ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-700'}" onclick={() => wali.select(k)}>
					<Avatar name={String(k.full_name)} size="sm" /><span class="max-w-24 truncate">{String(k.full_name).split(" ")[0]}</span><span class="rounded px-1 text-[11px] font-semibold {on ? 'bg-teal-900/40' : 'bg-white text-slate-600'}">{wali.unitShort(k)}</span>
				</button>
			{/each}
		</div>
	{/snippet}
	{@render children()}
</PortalShell>
