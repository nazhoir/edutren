<script lang="ts">
// Light/dark switch. The choice is kept in localStorage and a cookie under the same
// name as edutren-website; app.html applies it before the first paint.
import { onMount } from "svelte";
import Icon from "./Icon.svelte";

interface Props {
	class?: string;
}

const { class: className = "" }: Props = $props();
let dark = $state(false);

const KEY = "edutren-theme";

onMount(() => {
	const saved = document.documentElement.dataset.theme;
	dark = saved
		? saved === "dark"
		: window.matchMedia("(prefers-color-scheme: dark)").matches;
});

function toggle() {
	dark = !dark;
	const value = dark ? "dark" : "light";
	document.documentElement.dataset.theme = value;
	try {
		localStorage.setItem(KEY, value);
		// biome-ignore lint/suspicious/noDocumentCookie: shared with edutren-website; not sensitive
		document.cookie = `${KEY}=${value}; path=/; max-age=31536000; SameSite=Lax`;
	} catch {
		// Private mode can block storage; the theme still changes for this page.
	}
}
</script>

<button
	type="button"
	class="inline-grid size-11 shrink-0 place-items-center rounded-xl text-slate-600 hover:bg-slate-100 hover:text-slate-900 print:hidden {className}"
	aria-label={dark ? "Pakai tema terang" : "Pakai tema gelap"}
	title={dark ? "Tema terang" : "Tema gelap"}
	aria-pressed={dark}
	onclick={toggle}
>
	<Icon name={dark ? "sun" : "moon"} size={18} />
</button>
