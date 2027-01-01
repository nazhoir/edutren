<script lang="ts">
// Always in view while an administrator works in someone else's account (K-122).
import { session } from "#lib";
import { roleByCode } from "../../shared/core/permissions";
import { Button, Icon } from "../../shared/ui/index";

let height = $state(0);
let now = $state(Date.now());
let leaving = $state(false);

const visit = $derived(session.impersonation);
const left = $derived(
	visit
		? Math.max(0, Math.ceil((Date.parse(visit.expires_at) - now) / 60_000))
		: 0,
);

$effect(() => {
	if (!visit) return;
	const timer = setInterval(() => (now = Date.now()), 20_000);
	return () => clearInterval(timer);
});

// The sticky headers below it start where this bar ends.
$effect(() => {
	document.documentElement.style.setProperty("--visit-bar", `${visit ? height : 0}px`);
});

async function leave() {
	leaving = true;
	await session.stopImpersonation();
}
</script>

{#if visit}
	<div bind:offsetHeight={height} role="status" class="sticky top-0 z-40 border-b border-amber-300 bg-amber-100 text-amber-950 print:hidden">
		<div class="mx-auto flex max-w-7xl items-center gap-3 px-4 py-2 sm:px-6">
			<Icon name="user" size={18} class="hidden shrink-0 sm:block" />
			<p class="min-w-0 flex-1 text-sm">
				Anda masuk sebagai <strong>{session.userName}</strong>{session.roleCode ? ` (${roleByCode(session.roleCode).label})` : ""}.
				<span class="hidden md:inline">Semua tindakan juga tercatat dengan nama Anda.</span>
				<span class="whitespace-nowrap">Sisa {left} menit.</span>
			</p>
			<Button size="sm" icon="arrow-left" class="shrink-0" loading={leaving} onclick={() => void leave()}>Akhiri<span class="hidden sm:inline"> dan kembali ke akun saya</span></Button>
		</div>
	</div>
{/if}
