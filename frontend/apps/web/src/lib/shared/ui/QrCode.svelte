<script lang="ts">
// A scannable QR code as SVG. It stays black on white in both themes so cameras can read it.
import qrcode from "qrcode-generator";

const { value, label }: { value: string; label: string } = $props();

const code = $derived.by(() => {
	const qr = qrcode(0, "M");
	qr.addData(value);
	qr.make();
	const size = qr.getModuleCount();
	let path = "";
	for (let row = 0; row < size; row++)
		for (let col = 0; col < size; col++)
			if (qr.isDark(row, col)) path += `M${col} ${row}h1v1h-1z`;
	return { size, path };
});
</script>

<svg
	viewBox="-2 -2 {code.size + 4} {code.size + 4}"
	class="block h-auto w-full"
	shape-rendering="crispEdges"
	role="img"
	aria-label={label}
>
	<rect x="-2" y="-2" width={code.size + 4} height={code.size + 4} fill="#ffffff" />
	<path d={code.path} fill="#000000" />
</svg>
