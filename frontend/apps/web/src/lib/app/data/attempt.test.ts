import { expect, test } from "bun:test";
import { attemptKeys } from "./attempt";

test("mencoba lagi memakai kunci yang sama, isian lain memakai kunci baru", () => {
	const keyFor = attemptKeys();
	const first = keyFor('{"quantity":5}');
	expect(first.length).toBeGreaterThan(0);
	expect(keyFor('{"quantity":5}')).toBe(first);
	expect(keyFor('{"quantity":6}')).not.toBe(first);
	expect(attemptKeys()('{"quantity":5}')).not.toBe(first);
});
