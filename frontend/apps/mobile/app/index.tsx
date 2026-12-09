import { Link } from "expo-router";
import { useEffect, useState } from "react";
import { ScrollView, Text, StyleSheet } from "react-native";
import { getToken, request } from "../lib/api";

const destinations = [
  { href: "/absen", label: "Presensi GPS", note: "Catat kehadiran dengan lokasi", modules: ["attendance"] },
  { href: "/expenses", label: "Klaim Nota", note: "Foto nota dan kirim ke approvals", modules: ["expenses"] },
  { href: "/approvals", label: "Persetujuan", note: "Setujui atau tolak pengajuan", modules: ["approvals"] },
  { href: "/sign", label: "Tanda Tangan", note: "Buka dokumen PDF bersegel", modules: ["sign"] },
  { href: "/ecard", label: "E-Card", note: "Tampilkan kartu digital", modules: ["id_cards"] },
  { href: "/wallet", label: "Dompet", note: "Saldo dan pembayaran", modules: ["wallet"] },
  {
    href: "/operasional",
    label: "Operasional",
    note: "Cutoff gaji, balik jurnal, kirim feeder",
    modules: ["payroll", "accounting", "pddikti_connector"],
  },
];

interface MeResponse {
  enabled_modules: string[];
}

export default function PortalScreen() {
  // null = belum tahu; tampilkan semua sampai /auth/me menjawab.
  const [enabled, setEnabled] = useState<string[] | null>(null);

  useEffect(() => {
    void (async () => {
      if (!(await getToken())) return;
      try {
        const me = await request<MeResponse>("/auth/me");
        setEnabled(me.enabled_modules);
      } catch {
        // Token kedaluwarsa: biarkan semua terlihat, layar login yang menangani.
      }
    })();
  }, []);

  const visible = enabled
    ? destinations.filter((item) => item.modules.some((code) => enabled.includes(code)))
    : destinations;

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Portal Postren</Text>
      <Text style={styles.subtitle}>Satu akun untuk Wali, Siswa, dan GTK.</Text>
      {visible.map((item) => (
        <Link key={item.href} href={item.href as never} style={styles.card}>
          <Text style={styles.cardTitle}>{item.label}</Text>
          <Text style={styles.cardNote}>{item.note}</Text>
        </Link>
      ))}
      {enabled && visible.length === 0 ? (
        <Text style={styles.cardNote}>
          Belum ada modul aktif. Pasang modul lewat menu Apps di web, lalu muat ulang aplikasi ini.
        </Text>
      ) : null}
      <Link href="/login" style={styles.login}>
        <Text style={styles.loginText}>Masuk dengan akun Postren</Text>
      </Link>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 28, fontWeight: "700", color: "#0f172a" },
  subtitle: { fontSize: 14, color: "#475569", marginBottom: 8 },
  card: {
    backgroundColor: "#ffffff",
    borderWidth: 1,
    borderColor: "#e2e8f0",
    borderRadius: 12,
    padding: 16,
    minHeight: 64,
  },
  cardTitle: { fontSize: 16, fontWeight: "600", color: "#0f766e" },
  cardNote: { fontSize: 13, color: "#475569", marginTop: 4 },
  login: { paddingVertical: 14, alignItems: "center" },
  loginText: { color: "#0f766e", fontWeight: "600" },
});
