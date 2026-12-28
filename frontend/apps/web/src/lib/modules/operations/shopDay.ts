// What the shop home shows, worked out from the shop's own sales and products.

export interface Sale {
	id: string;
	sale_number: string;
	payment_method: string;
	total_minor: number;
	status: string;
	created_at: string;
	buyer_name?: string | null;
}

export interface Product {
	id: string;
	name: string;
	unit: string;
	stock_qty: number;
	min_stock: number;
	/** `false`: nobody counts it, so it never runs low. */
	track_stock: boolean;
	status: string;
}

export function startOfDay(now: Date): Date {
	return new Date(now.getFullYear(), now.getMonth(), now.getDate());
}

/** Sales of the day that were not cancelled. */
export function soldToday(
	sales: readonly Sale[],
	now: Date,
): { count: number; total: number } {
	const from = startOfDay(now).getTime();
	const today = sales.filter(
		(sale) =>
			sale.status !== "VOIDED" && new Date(sale.created_at).getTime() >= from,
	);
	return {
		count: today.length,
		total: today.reduce((sum, sale) => sum + sale.total_minor, 0),
	};
}

/** Counted goods at or under their minimum, the emptiest first. */
export function runningLow(products: readonly Product[]): Product[] {
	return products
		.filter(
			(product) =>
				product.status === "ACTIVE" &&
				product.track_stock &&
				product.stock_qty <= product.min_stock,
		)
		.sort(
			(a, b) => a.stock_qty - b.stock_qty || a.name.localeCompare(b.name, "id"),
		);
}
