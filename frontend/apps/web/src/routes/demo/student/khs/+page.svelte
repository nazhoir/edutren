<script lang="ts">
	import { db } from "../../../../lib/demo/data/db.svelte";
	import PageHeader from "../../../../lib/demo/ui/PageHeader.svelte";
	import Transcript from "../../../../lib/demo/widgets/Transcript.svelte";
</script>

<svelte:head><title>KHS & transkrip · Portal · Edutren (demo)</title></svelte:head>

<PageHeader title="KHS & transkrip" description="Kartu hasil studi per semester, transkrip kumulatif, dan IPK." icon="file-text" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "KHS" }]} />
<Transcript studentId={db.persona.studentId} />
