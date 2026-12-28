import type { ModuleUi } from "../types";
import { ASSET } from "./common";

export const guestHouse: ModuleUi = {
	code: "guest_house",
	label: "Penginapan Tamu",
	icon: "bed",
	description:
		"Kamar tamu dan pemesanan untuk wali yang berkunjung; pemesanan yang tanggalnya bertumpuk ditolak otomatis.",
	views: [
		{
			key: "pemesanan",
			table: "gst_bookings",
			label: "Pemesanan",
			singular: "Pemesanan",
			icon: "calendar",
			columns: [
				"room_id",
				"guest_name",
				"check_in",
				"check_out",
				"guest_count",
				"status",
			],
			search: ["guest_name"],
			filters: ["status"],
			...ASSET,
			form: [
				{
					title: "Pemesanan",
					fields: [
						"room_id",
						"guest_name",
						"guest_phone",
						"guest_count",
						"check_in",
						"check_out",
						"note",
					],
				},
			],
		},
		{
			key: "kamar",
			table: "gst_rooms",
			label: "Kamar",
			singular: "Kamar",
			icon: "door",
			columns: ["name", "capacity", "rate_minor", "status"],
			search: ["name"],
			filters: ["status"],
			...ASSET,
			form: [
				{
					title: "Kamar",
					fields: ["name", "capacity", "rate_minor", "note"],
				},
			],
			children: [
				{
					table: "gst_bookings",
					fk: "room_id",
					label: "Pemesanan",
					columns: ["guest_name", "check_in", "check_out", "status"],
				},
			],
		},
	],
};
