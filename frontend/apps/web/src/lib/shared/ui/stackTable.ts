/**
 * Attachment for data tables: on a phone each row becomes a card, with the column name beside
 * every value, instead of a table that must be pushed sideways. The cells get their column name
 * from the table head, so the markup stays an ordinary table. The layout is `.stack-table` in
 * `app.css`.
 */
export function stackTable(table: HTMLTableElement) {
	table.classList.add("stack-table");
	const label = () => {
		const heads = [
			...table.querySelectorAll<HTMLTableCellElement>("thead tr:last-child th"),
		].map((cell) =>
			cell.querySelector(".sr-only") ? "" : (cell.textContent?.trim() ?? ""),
		);
		for (const row of table.querySelectorAll<HTMLTableRowElement>("tbody tr")) {
			// A row that spans the table is a heading or a message of its own.
			const own = row.cells.length !== heads.length;
			for (const [index, cell] of [...row.cells].entries()) {
				const text = own ? "" : (heads[index] ?? "");
				if (cell.dataset.label !== text) cell.dataset.label = text;
			}
		}
	};
	label();
	const observer = new MutationObserver(label);
	observer.observe(table, {
		childList: true,
		subtree: true,
		characterData: true,
	});
	return () => observer.disconnect();
}

/** Value of `data-empty`: a card leaves the cell out, since "—" beside a name says nothing. */
export const isBlank = (value: unknown): boolean =>
	value === null ||
	value === undefined ||
	value === "" ||
	(Array.isArray(value) && value.length === 0);
