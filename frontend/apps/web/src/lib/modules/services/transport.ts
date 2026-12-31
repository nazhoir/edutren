import type { ModuleUi } from "../types";
import { ASSET } from "./common";

export const transport: ModuleUi = {
	code: "transport",
	label: "Antar Jemput",
	icon: "map-pin",
	description:
		"Armada, rute, penumpang tetap, dan catatan jemput/antar harian di kendaraan.",
	views: [
		{
			key: "rute",
			table: "trn_routes",
			label: "Rute",
			singular: "Rute",
			icon: "compass",
			columns: ["name", "vehicle_id", "departs_at", "status"],
			search: ["name"],
			filters: ["status"],
			...ASSET,
			form: [
				{
					title: "Rute",
					fields: ["name", "vehicle_id", "departs_at", "note"],
				},
			],
			children: [
				{
					table: "trn_passengers",
					fk: "route_id",
					label: "Penumpang",
					columns: ["passenger_name", "stop_name"],
					create: true,
				},
				{
					table: "trn_boardings",
					fk: "route_id",
					label: "Jemput/antar",
					columns: ["passenger_id", "direction", "boarded_at"],
				},
			],
		},
		{
			key: "kendaraan",
			table: "trn_vehicles",
			label: "Kendaraan",
			singular: "Kendaraan",
			icon: "box",
			columns: ["plate_no", "name", "capacity", "driver_name", "status"],
			search: ["plate_no"],
			filters: ["status"],
			...ASSET,
			form: [
				{
					title: "Kendaraan",
					fields: [
						"plate_no",
						"name",
						"capacity",
						"driver_name",
						"driver_phone",
					],
				},
			],
		},
		{
			key: "penumpang",
			table: "trn_passengers",
			label: "Penumpang",
			singular: "Penumpang",
			icon: "users",
			columns: ["route_id", "passenger_name", "stop_name"],
			search: ["passenger_name"],
			...ASSET,
			form: [
				{
					title: "Penumpang",
					fields: ["route_id", "person_id", "passenger_name", "stop_name"],
				},
			],
		},
		{
			key: "jemput-antar",
			table: "trn_boardings",
			label: "Jemput & antar",
			singular: "Catatan jemput/antar",
			icon: "check-circle",
			columns: ["route_id", "passenger_id", "direction", "boarded_at"],
			filters: ["direction"],
			...ASSET,
			form: [
				{
					title: "Catat jemput/antar",
					fields: ["passenger_id", "direction"],
				},
			],
		},
	],
};
