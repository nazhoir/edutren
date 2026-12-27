// What the shop owes the owners of goods on consignment.
export interface SoldGoods {
	product_id: string;
	product_name: string;
	quantity: number;
	amount_minor: number;
}

/** A line on the screen; `entry_id` is set when it was entered by hand and can be removed. */
export interface DueLine extends SoldGoods {
	entry_id: string | null;
}

export interface ConsignorDue {
	/** Empty for goods whose owner is not filled in yet. */
	supplier_id: string | null;
	supplier_name: string | null;
	total_minor: number;
	items: DueLine[];
}

export interface Dues {
	/** Can be paid now. */
	payable: (ConsignorDue & { supplier_id: string })[];
	/** Paid for sales that were voided later; the next sales make up for it. */
	ahead: (ConsignorDue & { supplier_id: string })[];
	/** Sold goods without an owner; somebody has to fill it in first. */
	unowned: DueLine[];
	total: number;
}

export function sortDues(rows: readonly ConsignorDue[]): Dues {
	const owned = rows.filter(
		(row): row is ConsignorDue & { supplier_id: string } =>
			row.supplier_id !== null,
	);
	const payable = owned.filter((row) => row.total_minor > 0);
	return {
		payable,
		ahead: owned.filter((row) => row.total_minor <= 0),
		unowned: rows
			.filter((row) => row.supplier_id === null)
			.flatMap((row) => row.items),
		total: payable.reduce((sum, row) => sum + row.total_minor, 0),
	};
}
