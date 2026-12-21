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
const VOID_TAGS = new Set(["br", "hr"]);
const ALIGNS = new Set(["left", "center", "right", "justify"]);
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
	const style = /\bstyle\s*=\s*("([^"]*)"|'([^']*)')/i.exec(raw);
	if (style) {
		const css = style[2] ?? style[3] ?? "";
		const align = /text-align\s*:\s*([a-z]+)/i.exec(css)?.[1]?.toLowerCase();
		if (align && ALIGNS.has(align)) out.push(`style="text-align:${align}"`);
	}
	if (tag === "td" || tag === "th") {
		const colspan = /\bcolspan\s*=\s*["']?(\d{1,2})/i.exec(raw)?.[1];
		if (colspan) out.push(`colspan="${Math.min(Number(colspan), 12)}"`);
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
			if (!closing) out += `<${name}>`;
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

export function plainTextToHtml(text: string): string {
	return text
		.split(/\n{2,}/)
		.map((block) => block.trim())
		.filter(Boolean)
		.map((block) => `<p>${escapeText(block).replace(/\n/g, "<br>")}</p>`)
		.join("");
}

/** Merge fields such as `{{nama}}` that the editor offers. */
export const MERGE_FIELDS = [
	{ key: "nama", label: "Nama" },
	{ key: "nomor_induk", label: "Nomor induk" },
	{ key: "kelas", label: "Kelas / jabatan" },
	{ key: "tanggal", label: "Tanggal surat" },
	{ key: "nomor_surat", label: "Nomor surat" },
	{ key: "tujuan", label: "Tujuan surat" },
	{ key: "keperluan", label: "Keperluan" },
	{ key: "lembaga", label: "Nama lembaga" },
] as const;

/**
 * Fills `{{field}}` placeholders. Values are escaped; unknown fields stay visible so
 * the writer notices them in the preview.
 */
export function fillMergeFields(html: string, values: Record<string, string>): string {
	return html.replace(/\{\{\s*([a-z_]+)\s*\}\}/g, (whole, key: string) => {
		const value = values[key];
		return value === undefined || value === "" ? whole : escapeText(value);
	});
}
