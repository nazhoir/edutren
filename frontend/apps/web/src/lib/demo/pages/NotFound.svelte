<script lang="ts">
	import Button from "../ui/Button.svelte";
	import EmptyState from "../ui/EmptyState.svelte";

	interface Props {
		what: string;
		back: string;
	}

	const { what, back }: Props = $props();
</script>

<EmptyState icon="search" title="Halaman tidak ditemukan" description="{what} tidak ada. Mungkin tautannya lama atau salah ketik.">
	<Button href={back} icon="arrow-left">Kembali</Button>
</EmptyState>
