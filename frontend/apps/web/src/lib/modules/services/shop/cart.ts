// The basket of a guardian: whole pieces, never more than the shop has.
export interface Product {
	id: string;
	name: string;
	description: string | null;
	price_minor: number;
	stock: number;
	in_stock: boolean;
}

export type Cart = Record<string, number>;

export function setQty(cart: Cart, product: Product, qty: number): Cart {
	const next = { ...cart };
	const amount = Math.min(Math.max(0, Math.trunc(qty) || 0), product.stock);
	if (amount > 0) next[product.id] = amount;
	else delete next[product.id];
	return next;
}

export function cartLines(cart: Cart, products: Product[]) {
	const lines = products
		.filter(({ id }) => cart[id])
		.map((product) => ({
			product,
			qty: cart[product.id],
			total: product.price_minor * cart[product.id],
		}));
	return { lines, total: lines.reduce((sum, line) => sum + line.total, 0) };
}

/** The products as they are now decide what may stay in the basket. */
export function fitCart(cart: Cart, products: Product[]): Cart {
	return products.reduce<Cart>(
		(next, product) => setQty(next, product, cart[product.id] ?? 0),
		{},
	);
}
