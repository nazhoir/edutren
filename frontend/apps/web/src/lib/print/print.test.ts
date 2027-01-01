import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, test } from "bun:test";
import {
	defaultProfile,
	normalizeProfile,
	pageRule,
	printable,
	profileForSave,
	profileProblem,
	resolveLayout,
} from "./profile";
import {
	fillMergeFields,
	fillMergeText,
	sanitizeLetterHtml,
	textOfHtml,
} from "./sanitize";

describe("print profile", () => {
	test("unknown or broken values fall back to defaults", () => {
		const p = normalizeProfile({ paper: "B5", font_family: "comic", margin_mm: { top: 99 } });
		expect(p.paper).toBe("A4");
		expect(p.font_family).toBe("times_new_roman");
		expect(p.margin_mm.top).toBe(20);
	});

	test("override changes one kind only", () => {
		const p = normalizeProfile({
			...defaultProfile("MA Contoh"),
			overrides: { report_cards: { paper: "F4", font_family: "arial", letterhead_enabled: false } },
		});
		const rapor = resolveLayout(p, "report_cards");
		const surat = resolveLayout(p, "letters");
		expect(rapor.heightMm).toBe(330);
		expect(rapor.fontStack.startsWith("Arial")).toBe(true);
		expect(rapor.letterhead).toBeNull();
		expect(surat.heightMm).toBe(297);
		expect(surat.letterhead?.lines[0]?.text).toBe("MA CONTOH");
	});

	test("landscape swaps the page size in @page", () => {
		const p = { ...defaultProfile(), orientation: "landscape" as const };
		expect(pageRule(resolveLayout(p, "general"))).toContain("size: 297mm 210mm");
	});

	test("checks the same limits as the backend", () => {
		const p = defaultProfile();
		expect(profileProblem(p)).toBeNull();
		expect(profileProblem({ ...p, font_size_pt: 20 })).toContain("8–16");
		expect(
			profileProblem({ ...p, overrides: { letters: { margin_mm: { top: 60, right: 0, bottom: 0, left: 0 } } } }),
		).toContain("Margin");
	});

	test("sample letterhead lines never reach paper", () => {
		const form = defaultProfile("MA Contoh");
		expect(form.letterhead.lines).toHaveLength(3);
		expect(printable(form).letterhead.lines.map((l) => l.text)).toEqual(["MA CONTOH"]);
		form.letterhead.lines[1].text = "Jl. Melati 1, Kudus";
		expect(printable(form).letterhead.lines).toHaveLength(2);
	});

	test("save drops empty lines and empty overrides", () => {
		const p = defaultProfile("X");
		p.letterhead.lines.push({ text: "   " });
		p.overrides = { letters: {}, receipts: { paper: "A5" } };
		const saved = profileForSave(p);
		expect(saved.letterhead.lines.every((l) => l.text.length > 0)).toBe(true);
		expect(Object.keys(saved.overrides ?? {})).toEqual(["receipts"]);
	});
});

describe("letter sanitizer", () => {
	test("keeps formatting and drops scripts and attributes", () => {
		const html = sanitizeLetterHtml(
			'<p style="text-align:center;color:red" onclick="x()">Halo <b>Bapak</b><script>alert(1)</script></p><img src=x onerror=alert(1)><a href="javascript:x">tautan</a>',
		);
		expect(html).toBe('<p style="text-align:center">Halo <b>Bapak</b></p>tautan');
	});

	test("closes open tags and escapes stray brackets", () => {
		expect(sanitizeLetterHtml("<p>1 < 2 & <i>miring")).toBe("<p>1 &lt; 2 &amp; <i>miring</i></p>");
	});

	test("a formatted text reads as plain lines in a list", () => {
		expect(textOfHtml("<p>Dengan <b>hormat</b>,</p><p>A &amp; B</p>")).toBe(
			"Dengan hormat,\nA & B",
		);
	});

	test("plain text becomes paragraphs", () => {
		expect(sanitizeLetterHtml("Dengan hormat,\n\nKami mengundang\nBapak.")).toBe(
			"<p>Dengan hormat,</p><p>Kami mengundang<br>Bapak.</p>",
		);
	});

	test("merge fields are escaped and unknown ones stay", () => {
		expect(fillMergeFields("{{nama}} {{x}}", { nama: "<Ali>" })).toBe("&lt;Ali&gt; {{x}}");
	});

	test("the texts above and below a page take the same fields, unescaped", () => {
		expect(fillMergeText("{nama} {{nama}} {x}", { nama: "R&D" })).toBe("R&D R&D {x}");
	});
});

test("lembar cetak hanya menyembunyikan halaman selama lembarnya ada", () => {
	const source = readFileSync(
		new URL("./PrintSheet.svelte", import.meta.url),
		"utf8",
	);
	expect(source).toContain(
		"body:has(> .edutren-print-root) > *:not(.edutren-print-root)",
	);
	expect(source).not.toContain("(body > *:not(.edutren-print-root))");
});

test("lembar yang dibagi per halaman tidak mengulang judul tabel hanya saat dicetak", () => {
	const source = readFileSync(new URL("./PrintSheet.svelte", import.meta.url), "utf8");
	expect(source).toMatch(/\.leaf-flow :global\(:is\(thead, tfoot\)\) \{\s*display: table-row-group;/);
});

test("tabel pada lembar cetak tidak memakai nama kelas tata letak Tailwind", () => {
	const root = new URL("../", import.meta.url);
	const printed = readdirSync(root, { recursive: true, encoding: "utf8" })
		.filter((name) => name.endsWith(".svelte"))
		.map((name) => [name, readFileSync(new URL(name, root), "utf8")] as const)
		.filter(([name, source]) => /Paper\.svelte$/.test(name) || source.includes("<PrintSheet"));
	expect(printed.length).toBeGreaterThan(5);
	for (const [name, source] of printed)
		expect(source, name).not.toMatch(/<table class="(?:[^"]* )?(?:grid|flex|block|contents)[ "]/);
});
