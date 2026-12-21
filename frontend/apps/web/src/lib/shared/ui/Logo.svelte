<script lang="ts">
// Edutren "Gerbang Ilmu" logo. Parts are colored through --logo-g (gate), --logo-a
// (gold star) and --logo-t (wordmark), so it follows the light/dark theme.
import logo from "./logo.json";

interface Props {
	variant?: "horizontal" | "symbol";
	class?: string;
	title?: string;
}

const {
	variant = "horizontal",
	class: className = "",
	title = "Edutren",
}: Props = $props();
const art = $derived(logo[variant]);
</script>

<svg
	class={className}
	viewBox={art.viewBox}
	xmlns="http://www.w3.org/2000/svg"
	role="img"
	aria-label={title}
>
	<!-- Static markup from logo.json (repository asset), not user content. -->
	{@html art.content}
</svg>
