import { describe, expect, test } from "bun:test";
import { strToU8, zipSync } from "fflate";
import { columnName, readCsv, readWorkbook, writeWorkbook } from "./xlsx";

const MAIN =
	'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"';

/** A workbook the way Excel writes it: shared strings, styles, formulas. */
function excelLike(
	sheet: string,
	extra: { styles?: string; shared?: string; pr?: string } = {},
): Uint8Array {
	return zipSync({
		"xl/workbook.xml": strToU8(
			`<workbook ${MAIN} xmlns:r="r">${extra.pr ?? ""}<sheets><sheet name="Lain" sheetId="1" state="hidden" r:id="rId1"/><sheet name="Data &amp; Isi" sheetId="2" r:id="rId2"/></sheets></workbook>`,
		),
		"xl/_rels/workbook.xml.rels": strToU8(
			'<Relationships><Relationship Id="rId1" Target="worksheets/a.xml"/><Relationship Target="/xl/worksheets/b.xml" Id="rId2"/></Relationships>',
		),
		"xl/worksheets/a.xml": strToU8(`<worksheet ${MAIN}/>`),
		"xl/worksheets/b.xml": strToU8(
			`<worksheet ${MAIN}><sheetData>${sheet}</sheetData></worksheet>`,
		),
		"xl/styles.xml": strToU8(extra.styles ?? ""),
		"xl/sharedStrings.xml": strToU8(extra.shared ?? ""),
	});
}

describe("berkas xlsx", () => {
	test("nama kolom", () => {
		expect([0, 25, 26, 51, 52, 701, 702].map(columnName)).toEqual([
			"A",
			"Z",
			"AA",
			"AZ",
			"BA",
			"ZZ",
			"AAA",
		]);
	});

	test("tulis lalu baca mempertahankan kode, tanda khusus, dan posisi", () => {
		const bytes = writeWorkbook([
			{
				name: "Data",
				columns: [{ width: 20, style: "text" }, { width: 10 }],
				rows: [
					[{ value: "NIK", style: "header" }, "Nama"],
					["0012345678901234", null],
					[],
					[null, 'A & B <"x"> \u0001 baris\ndua'],
					["5", 12.5],
				],
			},
		]);
		const [sheet] = readWorkbook(bytes).sheets;
		expect(sheet.name).toBe("Data");
		expect(sheet.rows[1]?.[0]?.value).toBe("0012345678901234");
		expect(sheet.rows[1]?.[1]).toBeUndefined();
		expect(sheet.rows[2]).toBeUndefined();
		expect(sheet.rows[3]?.[1]?.value).toBe('A & B <"x">  baris\ndua');
		expect(sheet.rows[4]?.[1]?.value).toBe(12.5);
	});

	test("membaca bentuk yang ditulis Excel", () => {
		const bytes = excelLike(
			`<row r="1" spans="1:3"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row>
			 <row r="4"><c r="A4" s="1"><v>40543</v></c><c r="B4" s="2"><v>40543</v></c><c r="C4" s="3"/><c r="D4"><f>1+1</f><v>2</v></c><c r="E4" t="str"><f>"a"</f><v>a&#38;b</v></c><c r="F4" t="b"><v>1</v></c></row>`,
			{
				pr: '<workbookPr date1904="1"/>',
				shared: `<sst ${MAIN}><si><t>Nama</t></si><si><r><t xml:space="preserve">Tang</t></r><r><rPr/><t>gal</t></r><rPh sb="0" eb="1"><t>x</t></rPh></si></sst>`,
				styles: `<styleSheet ${MAIN}><numFmts><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/><numFmt numFmtId="165" formatCode="&quot;hari&quot; 0"/></numFmts><cellStyleXfs><xf numFmtId="14"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="14"/></cellXfs></styleSheet>`,
			},
		);
		const book = readWorkbook(bytes);
		expect(book.date1904).toBe(true);
		expect(book.sheets.map((s) => s.name)).toEqual(["Data & Isi"]);
		const { rows } = book.sheets[0];
		expect(rows[0]?.map((c) => c?.value)).toEqual([
			"Nama",
			undefined,
			"Tanggal",
		]);
		expect(rows[3]?.[0]).toEqual({ value: 40543, date: true });
		expect(rows[3]?.[1]).toEqual({ value: 40543 });
		expect(rows[3]?.slice(2).map((c) => c?.value)).toEqual([
			undefined,
			2,
			"a&b",
			true,
		]);
	});

	test("berkas yang bukan xlsx ditolak dengan pesan jelas", () => {
		expect(() => readWorkbook(new Uint8Array([0xd0, 0xcf, 1]))).toThrow(
			/\.xls lama/,
		);
		expect(() => readWorkbook(strToU8("halo"))).toThrow(/bukan berkas Excel/);
		expect(() =>
			readWorkbook(new Uint8Array([0x50, 0x4b, 3, 4, 9, 9])),
		).toThrow(/rusak/);
		expect(() => readWorkbook(zipSync({ "a.txt": strToU8("x") }))).toThrow(
			/bukan berkas Excel/,
		);
	});

	test("isi yang mengembang terlalu besar ditolak", () => {
		const bomb = zipSync({
			"xl/workbook.xml": new Uint8Array(61 * 1024 * 1024),
		});
		expect(bomb.length).toBeLessThan(1024 * 1024);
		expect(() => readWorkbook(bomb)).toThrow(/terlalu besar/);
	});

	test("csv dengan titik koma dan kutip", () => {
		const { rows } = readCsv(
			'\ufeffNama;Alamat\r\n"Budi; S.Pd";"Jl. ""A"""\r\n;x\n',
		).sheets[0];
		expect(rows.map((r) => r.map((c) => c?.value))).toEqual([
			["Nama", "Alamat"],
			["Budi; S.Pd", 'Jl. "A"'],
			[undefined, "x"],
		]);
	});
});
