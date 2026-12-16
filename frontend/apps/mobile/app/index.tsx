import { Link, useRouter } from "expo-router";
import { useEffect, useState } from "react";
import { ScrollView, Text, StyleSheet, TouchableOpacity } from "react-native";
import { getToken, logout, request } from "../lib/api";
import {
  clearBootstrapCache,
  loadBootstrap,
  type LoadedBootstrap,
} from "../lib/bootstrap";

const destinations = [
  { key: "absen", href: "/absen", label: "Presensi GPS", note: "Catat kehadiran dengan lokasi", modules: ["attendance"] },
  { key: "expenses", href: "/expenses", label: "Klaim Nota", note: "Foto nota dan kirim ke approvals", modules: ["expenses"] },
  { key: "approvals", href: "/approvals", label: "Persetujuan", note: "Setujui atau tolak pengajuan", modules: ["approvals"] },
  { key: "sign", href: "/sign", label: "Tanda Tangan", note: "Buka dokumen PDF bersegel", modules: ["sign"] },
  { key: "ecard", href: "/ecard", label: "E-Card", note: "Tampilkan kartu digital", modules: ["id_cards"] },
  { key: "wallet", href: "/wallet", label: "Dompet", note: "Saldo dan pembayaran", modules: ["wallet"] },
  {
    key: "operasional",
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
  const router = useRouter();
  // null = belum tahu; tampilkan semua sampai bootstrap / /auth/me menjawab.
  const [enabled, setEnabled] = useState<string[] | null>(null);
  const [bootstrap, setBootstrap] = useState<LoadedBootstrap | null>(null);
  const [signedIn, setSignedIn] = useState(false);

  useEffect(() => {
    void (async () => {
      if (!(await getToken())) return;
      setSignedIn(true);
      try {
        const fresh = await loadBootstrap();
        if (fresh) {
          setBootstrap(fresh);
          return;
        }
      } catch {
        // Bootstrap gagal: coba /auth/me agar daftar modul tetap terisi.
      }
      try {
        const me = await request<MeResponse>("/auth/me");
        setEnabled(me.enabled_modules);
      } catch {
        // Token kedaluwarsa: biarkan semua terlihat, layar login yang menangani.
      }
    })();
  }, []);

  // Layar SDUI baru (mis. daftar tagihan anak) muncul hanya dari manifest
  // server; layar native tetap dirutekan ke berkas native-nya.
  const manifestDestinations = bootstrap?.manifestData?.screens.map((screen) => ({
    key: screen.key,
    href: screen.renderer === "sdui" ? `/sdui/${screen.key}` : `/${screen.key}`,
    label: screen.title,
    note: screen.note ?? "",
  }));
  const visible = manifestDestinations
    ? manifestDestinations
    : enabled
      ? destinations
          .filter((item) => item.modules.some((code) => enabled.includes(code)))
          .map(({ key, href, label, note }) => ({ key, href, label, note }))
      : destinations.map(({ key, href, label, note }) => ({ key, href, label, note }));

  // Feature yang dimatikan kebijakan, butuh versi lebih baru, atau butuh
  // kapabilitas native yang tidak dimiliki perangkat ini.
  const unavailable = bootstrap?.features.filter((item) => !item.enabled && item.message) ?? [];
  const update = bootstrap?.update;

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>{bootstrap?.brand?.display_name ?? "Portal Edutren"}</Text>
      <Text style={styles.subtitle}>Satu akun untuk Wali, Siswa, dan GTK.</Text>
      {update?.available ? (
        <Text style={styles.notice}>
          {update.required ? "Pembaruan wajib tersedia." : "Pembaruan tersedia."}
          {update.latest_version ? ` Versi terbaru ${update.latest_version}.` : ""}
          {update.release_notes ? ` ${update.release_notes}` : ""}
        </Text>
      ) : null}
      {visible.map((item) => (
        <Link key={item.href} href={item.href as never} style={styles.card}>
          <Text style={styles.cardTitle}>{item.label}</Text>
          <Text style={styles.cardNote}>{item.note}</Text>
        </Link>
      ))}
      {unavailable.map((item) => (
        <Text key={item.key} style={styles.unavailable}>
          {item.label}: {item.message}
        </Text>
      ))}
      {(bootstrap || enabled) && visible.length === 0 ? (
        <Text style={styles.cardNote}>
          Belum ada modul aktif. Pasang modul lewat menu Apps di web, lalu muat ulang aplikasi ini.
        </Text>
      ) : null}
      <Link href="/login" style={styles.login}>
        <Text style={styles.loginText}>Masuk dengan akun Edutren</Text>
      </Link>
      {signedIn ? (
        <TouchableOpacity
          style={styles.login}
          onPress={() => {
            void (async () => {
              await clearBootstrapCache();
              await logout();
              setSignedIn(false);
              setBootstrap(null);
              router.replace("/login");
            })();
          }}
        >
          <Text style={styles.loginText}>Keluar</Text>
        </TouchableOpacity>
      ) : null}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 28, fontWeight: "700", color: "#0f172a" },
  subtitle: { fontSize: 14, color: "#475569", marginBottom: 8 },
  notice: {
    backgroundColor: "#ccfbf1",
    borderRadius: 8,
    padding: 12,
    fontSize: 13,
    color: "#115e59",
  },
  unavailable: {
    fontSize: 12,
    color: "#64748b",
    paddingHorizontal: 4,
  },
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
