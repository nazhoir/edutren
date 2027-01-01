// Allow-list sanitizer for letter bodies written in the letter editor. It rebuilds the
// markup from scratch: only the tags below survive, attributes are dropped except a
// text-align style and table colspan, and every other `<`/`>` is escaped. It needs no
// DOM, so the same function runs in tests, in the browser, and during SSR.

const BLOCK_TAGS = new Set([
	"p",
	"div",
	"h3",
	"h4",
	"ul",
	"ol",
	"li",
	"table",
	"thead",
	"tbody",
	"tr",
	"td",
	"th",
	"blockquote",
]);
const INLINE_TAGS = new Set(["b", "strong", "i", "em", "u", "s", "sub", "sup", "span"]);
const VOID_TAGS = new Set(["br", "hr", "img"]);
const ALIGNS = new Set(["left", "center", "right", "justify"]);
const SAFE_DATA_IMG = /^data:image\/(?:png|jpeg|webp|svg\+xml);base64,[a-zA-Z0-9+/=\s]+$/;
const SAFE_HEX = /^#[0-9a-fA-F]{3,8}$/;
/** Tags whose contents are dropped as well, not just the tag. */
const DROP_WITH_CONTENT = new Set(["script", "style", "iframe", "object", "embed", "template", "noscript", "svg", "math"]);

const TAG_RE = /<\/?([a-zA-Z][a-zA-Z0-9]*)\b([^>]*)>|<!--[\s\S]*?-->/g;

function escapeText(text: string): string {
	return text
		.replace(/&(?!(?:amp|lt|gt|quot|#39|nbsp|#\d{1,6});)/g, "&amp;")
		.replace(/</g, "&lt;")
		.replace(/>/g, "&gt;");
}

function cleanAttributes(tag: string, raw: string): string {
	const out: string[] = [];
	if (tag === "img") {
		const src = /\bsrc\s*=\s*("([^"]*)"|'([^']*)')/i.exec(raw);
		const val = (src?.[2] ?? src?.[3] ?? "").trim();
		if (!SAFE_DATA_IMG.test(val)) return ' alt=""';
		out.push(`src="${val}"`);
		const alt = /\balt\s*=\s*("([^"]*)"|'([^']*)')/i.exec(raw);
		out.push(`alt="${escapeText((alt?.[2] ?? alt?.[3] ?? "").slice(0, 120))}"`);
		const width = /\bwidth\s*=\s*["']?(\d{2,4})/i.exec(raw)?.[1];
		if (width) out.push(`width="${Math.min(Number(width), 800)}"`);
		out.push('style="max-width:100%;height:auto"');
		return ` ${out.join(" ")}`;
	}
	const style = /\bstyle\s*=\s*("([^"]*)"|'([^']*)')/i.exec(raw);
	if (style) {
		const css = style[2] ?? style[3] ?? "";
		const safeCss: string[] = [];
		const align = /text-align\s*:\s*([a-z]+)/i.exec(css)?.[1]?.toLowerCase();
		if (align && ALIGNS.has(align)) safeCss.push(`text-align:${align}`);
		const color = /(?:^|;)\s*color\s*:\s*(#[0-9a-fA-F]{3,8})/i.exec(css)?.[1];
		if (color && SAFE_HEX.test(color)) safeCss.push(`color:${color}`);
		const fontSize = /font-size\s*:\s*(\d{1,2}(?:\.\d+)?)(pt|px)/i.exec(css);
		if (fontSize) safeCss.push(`font-size:${Math.min(28, Math.max(7, Number(fontSize[1])))}${fontSize[2]}`);
		const indent = /text-indent\s*:\s*(\d{1,2}(?:\.\d+)?)(mm|em|px)/i.exec(css);
		if (indent) safeCss.push(`text-indent:${Math.min(40, Number(indent[1]))}${indent[2]}`);
		const marginLeft = /margin-left\s*:\s*(\d{1,2}(?:\.\d+)?)(mm|em|px)/i.exec(css);
		if (marginLeft) safeCss.push(`margin-left:${Math.min(40, Number(marginLeft[1]))}${marginLeft[2]}`);
		if (safeCss.length) out.push(`style="${safeCss.join(";")}"`);
	}
	if (tag === "td" || tag === "th") {
		const colspan = /\bcolspan\s*=\s*["']?(\d{1,2})/i.exec(raw)?.[1];
		if (colspan) out.push(`colspan="${Math.min(Number(colspan), 12)}"`);
	}
	if (/\bclass\s*=\s*["']page-break["']/i.test(raw)) {
		out.push('class="page-break"');
	}
	return out.length ? ` ${out.join(" ")}` : "";
}

/** Returns safe HTML for `{@html}`; plain text input becomes paragraphs. */
export function sanitizeLetterHtml(input: string): string {
	const source = looksLikeHtml(input) ? input : plainTextToHtml(input);
	let out = "";
	let last = 0;
	let dropping: string | null = null;
	const open: string[] = [];
	for (const match of source.matchAll(TAG_RE)) {
		const index = match.index ?? 0;
		if (!dropping) out += escapeText(source.slice(last, index));
		last = index + match[0].length;
		const name = match[1]?.toLowerCase();
		if (!name) continue; // comment
		const closing = match[0].startsWith("</");
		if (dropping) {
			if (closing && name === dropping) dropping = null;
			continue;
		}
		if (DROP_WITH_CONTENT.has(name)) {
			if (!closing && !match[0].endsWith("/>")) dropping = name;
			continue;
		}
		if (VOID_TAGS.has(name)) {
			if (!closing) {
				if (name === "img") {
					const attrs = cleanAttributes("img", match[2] ?? "");
					if (attrs.includes('src="data:image/')) {
						out += `<img${attrs}>`;
					}
				} else if (name === "hr" && /\bpage-break\b/i.test(match[2] ?? "")) {
					out += '<hr class="page-break">';
				} else {
					out += `<${name}>`;
				}
			}
			continue;
		}
		if (!BLOCK_TAGS.has(name) && !INLINE_TAGS.has(name)) continue;
		if (closing) {
			const at = open.lastIndexOf(name);
			if (at === -1) continue;
			while (open.length > at) out += `</${open.pop()}>`;
		} else {
			out += `<${name}${cleanAttributes(name, match[2] ?? "")}>`;
			open.push(name);
		}
	}
	if (!dropping) out += escapeText(source.slice(last));
	while (open.length) out += `</${open.pop()}>`;
	return out;
}

export function looksLikeHtml(text: string): boolean {
	return /<(p|div|br|b|strong|i|em|u|ul|ol|li|table|h3|h4|span)\b/i.test(text);
}

/** What a formatted text says, a line per block, for lists and details that show no layout. */
export function textOfHtml(html: string): string {
	return html
		.replace(/<!--[\s\S]*?-->/g, "")
		.replaceAll("[PAGE_BREAK]", "\n")
		.replace(/<br\s*\/?>|<\/(?:p|div|li|tr|h[1-6])>/gi, "\n")
		.replace(/<[^>]*>/g, "")
		.replace(/&nbsp;/g, " ")
		.replace(/&lt;/g, "<")
		.replace(/&gt;/g, ">")
		.replace(/&quot;/g, '"')
		.replace(/&#39;/g, "'")
		.replace(/&amp;/g, "&")
		.replace(/\n{2,}/g, "\n")
		.trim();
}

export function plainTextToHtml(text: string): string {
	return text
		.split(/\n{2,}/)
		.map((block) => block.trim())
		.filter(Boolean)
		.map((block) => `<p>${escapeText(block).replace(/\n/g, "<br>")}</p>`)
		.join("");
}

/** Merge fields offered by the Letter Studio (`{var}` and legacy `{{var}}`). */
export const MERGE_FIELDS = [
	{ key: "nama_penerima", label: "Nama penerima" },
	{ key: "jabatan_penerima", label: "Jabatan penerima" },
	{ key: "alamat_penerima", label: "Alamat penerima" },
	{ key: "tanggal_surat", label: "Tanggal surat" },
	{ key: "nomor_surat", label: "Nomor surat" },
	{ key: "perihal", label: "Perihal" },
	{ key: "lampiran", label: "Lampiran" },
	{ key: "kode_surat", label: "Kode klasifikasi" },
	{ key: "nama_organisasi", label: "Nama organisasi" },
	{ key: "nama_penandatangan", label: "Nama penandatangan" },
] as const;

/**
 * Fills `{{field}}` and `{field}` placeholders in HTML. Values are escaped; unknown fields stay
 * visible so the writer notices them in the preview.
 */
export const fillMergeFields = (html: string, values: Record<string, string>): string =>
	fillPlaceholders(html, values, escapeText);

/** The same for plain text, which Svelte escapes itself. */
export const fillMergeText = (text: string, values: Record<string, string>): string =>
	fillPlaceholders(text, values, (value) => value);

function fillPlaceholders(
	source: string,
	values: Record<string, string>,
	write: (value: string) => string,
): string {
	const fill = (whole: string, key: string) => (values[key] ? write(values[key]) : whole);
	return source
		.replace(/\{\{\s*([a-z_]+)\s*\}\}/g, fill)
		.replace(/\{([a-z_]+)\}/g, fill);
}
