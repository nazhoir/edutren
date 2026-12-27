import { describe, expect, test } from "bun:test";
import {
	chunks,
	clientIdOf,
	passwordCsv,
	readKeyFile,
	unitChoices,
} from "./api";

describe("Google Workspace", () => {
	test("kata sandi sementara ditulis sebagai CSV yang aman dibuka di Excel", () => {
		const csv = passwordCsv([
			{
				full_name: 'Budi "Bud" Santoso, S.Pd',
				email: "budi@sekolah.id",
				unit: "=1+1",
				password: "abcd-efgh-jkmn",
			},
		]);
		expect(csv.split("\r\n")).toEqual([
			'"Nama","Kelas atau jabatan","Email","Kata sandi sementara"',
			'"Budi ""Bud"" Santoso, S.Pd","\'=1+1","budi@sekolah.id","abcd-efgh-jkmn"',
		]);
	});

	test("daftar dipecah sesuai batas server", () => {
		expect(chunks([1, 2, 3, 4, 5], 2)).toEqual([[1, 2], [3, 4], [5]]);
		expect(chunks([], 2)).toEqual([]);
	});

	test("berkas kunci yang salah dikenali sebelum dikirim", () => {
		expect(readKeyFile("bukan json")).toHaveProperty("problem");
		expect(readKeyFile('{"type":"authorized_user"}')).toHaveProperty("problem");
		const key = JSON.stringify({
			type: "service_account",
			client_email: "edutren@proyek.iam.gserviceaccount.com",
			private_key: "x",
			client_id: "123",
		});
		expect(readKeyFile(key)).toEqual({
			client_email: "edutren@proyek.iam.gserviceaccount.com",
		});
		expect(clientIdOf(key)).toBe("123");
	});

	test("unit organisasi diurutkan bersama akarnya tanpa ganda", () => {
		expect(
			unitChoices(
				[
					{ name: "Siswa", path: "/Siswa" },
					{ name: "Guru", path: "/Guru" },
				],
				"/",
			),
		).toEqual(["/", "/Guru", "/Siswa"]);
	});
});
