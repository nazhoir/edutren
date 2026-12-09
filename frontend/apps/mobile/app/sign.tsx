import { useEffect, useState } from "react";
import { Alert, ScrollView, Text, TouchableOpacity, View } from "react-native";
import { ApiError, list, request } from "../lib/api";
import { styles } from "../lib/styles";

interface DocumentItem {
  id: string;
  title: string;
  sha256_hex: string;
  verification_url: string;
}

export default function SignScreen() {
  const [items, setItems] = useState<DocumentItem[]>([]);

  useEffect(() => {
    list<DocumentItem>("/sign")
      .then(setItems)
      .catch((error: unknown) =>
        Alert.alert("Dokumen", error instanceof ApiError ? error.message : "Gagal memuat dokumen."),
      );
  }, []);

  async function openPdf(id: string) {
    try {
      await request(`/sign/${id}/pdf`);
      Alert.alert("PDF", "Dokumen tersedia di endpoint PDF.");
    } catch (error) {
      Alert.alert("Gagal", error instanceof ApiError ? error.message : "Gagal membuka PDF.");
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Tanda Tangan</Text>
      {items.length === 0 && <Text style={styles.note}>Belum ada dokumen.</Text>}
      {items.map((item) => (
        <View key={item.id} style={styles.card}>
          <Text style={styles.note}>{item.title}</Text>
          <Text style={styles.note}>SHA-256: {item.sha256_hex.slice(0, 16)}</Text>
          <TouchableOpacity style={styles.button} onPress={() => void openPdf(item.id)}>
            <Text style={styles.buttonText}>Lihat PDF</Text>
          </TouchableOpacity>
        </View>
      ))}
    </ScrollView>
  );
}
