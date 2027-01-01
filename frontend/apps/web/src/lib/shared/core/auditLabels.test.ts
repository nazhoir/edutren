// Every action the server writes to the audit log reads as Indonesian on `/audit` and the home page.
import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { auditActionIsKnown } from "./labels";

const CRATES = join(import.meta.dir, "../../../../../../../backend/crates");

test("setiap tindakan di log audit punya label", () => {
	const codes = new Set<string>();
	for (const file of readdirSync(CRATES, { recursive: true }) as string[]) {
		if (!file.endsWith(".rs") || !file.includes("src")) continue;
		const source = readFileSync(join(CRATES, file), "utf8");
		for (const [, code] of source.matchAll(/\baction: "([A-Z_]+)"/g))
			codes.add(code);
		// The helpers of a module take the action as an argument of `audit(...)` or `log(...)`.
		for (const [, code] of source.matchAll(
			/\b(?:audit|log)\(\s*(?:&[^"()]*,)?[^"();]*(?:"[a-z_.]+",[^"();]*)?"([A-Z]+(?:_[A-Z]+)+)"/g,
		))
			codes.add(code);
	}
	expect(codes.size).toBeGreaterThan(80);
	expect([...codes].filter((code) => !auditActionIsKnown(code)).sort()).toEqual(
		[],
	);
});
