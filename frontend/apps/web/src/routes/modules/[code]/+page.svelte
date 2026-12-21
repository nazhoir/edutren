<script lang="ts">
// Module home: a list of screens per submenu. Data details live at `/modules/<code>/<view>`.
import { page } from "$app/state";
import ModuleHome from "../../../lib/app/ModuleHome.svelte";

const code = $derived(page.params.code ?? "");
</script>

<ModuleHome {code} />
