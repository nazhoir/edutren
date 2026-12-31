import type { ModuleUi } from "../types";

export const parentShop: ModuleUi = {
	code: "parent_shop",
	label: "Toko Online Wali",
	icon: "cart",
	description:
		"Katalog kebutuhan siswa/santri yang dipesan wali dari portal; koperasi menyiapkan dan menyerahkan pesanan.",
	views: [
		{
			key: "pesanan",
			table: "shp_orders",
			label: "Pesanan",
			singular: "Pesanan",
			icon: "inbox",
			columns: [
				"order_no",
				"buyer_name",
				"recipient_name",
				"total_minor",
				"status",
				"payment_method",
				"created_at",
			],
			search: ["buyer_name"],
			filters: ["status"],
			read: ["STORE_SELL", "STORE_MANAGE"],
			write: "STORE_SELL",
			create: false,
			children: [
				{
					table: "shp_order_items",
					fk: "order_id",
					label: "Barang",
					columns: ["product_id", "qty", "price_minor"],
				},
			],
		},
		{
			key: "produk",
			table: "shp_products",
			label: "Produk",
			singular: "Produk",
			icon: "package",
			columns: ["name", "price_minor", "stock", "status"],
			search: ["name"],
			filters: ["status"],
			read: ["STORE_SELL", "STORE_MANAGE"],
			write: "STORE_MANAGE",
			form: [
				{
					title: "Produk",
					fields: ["name", "price_minor", "stock", "description"],
				},
			],
		},
		{
			key: "rincian-pesanan",
			table: "shp_order_items",
			label: "Rincian pesanan",
			singular: "Barang pesanan",
			hidden: true,
			readonly: true,
			read: ["STORE_SELL", "STORE_MANAGE"],
		},
	],
};
