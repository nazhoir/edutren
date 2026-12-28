import type { ModuleUi } from "../types";

export const inventory: ModuleUi = {
	code: "inventory",
	label: "Inventaris",
	icon: "box",
	description:
		"Gudang ATK & bahan habis pakai sekolah (stok barang dagangan toko dikelola di modul Toko).",
	views: [
		{
			key: "stok",
			table: "mod_inventory_stock",
			label: "Saldo stok",
			singular: "Stok",
			icon: "box",
			columns: ["item_id", "quantity"],
			sort: { field: "quantity", dir: "asc" },
			readonly: true,
			read: ["ASSET_MANAGE", "STORE_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
			custom: "inventory/stock",
		},
		{
			key: "barang",
			table: "mod_inventory_items",
			label: "Barang",
			singular: "Barang",
			icon: "package",
			columns: ["sku", "name", "unit", "price_minor", "warehouse_id"],
			fields: { price_minor: { label: "Harga jual" } },
			search: ["sku", "name"],
			filters: ["warehouse_id"],
			read: ["ASSET_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
			archivable: true,
			children: [
				{
					table: "mod_inventory_stock",
					fk: "item_id",
					label: "Stok",
					columns: ["quantity"],
				},
			],
		},
		{
			key: "gudang",
			table: "mod_inventory_warehouses",
			label: "Gudang",
			singular: "Gudang",
			icon: "warehouse",
			columns: ["code", "name"],
			search: ["code", "name"],
			read: ["ASSET_MANAGE", "FINANCE_READ"],
			write: "ASSET_MANAGE",
			archivable: true,
			children: [
				{
					table: "mod_inventory_items",
					fk: "warehouse_id",
					label: "Barang",
					columns: ["sku", "name", "unit"],
				},
			],
		},
	],
};
