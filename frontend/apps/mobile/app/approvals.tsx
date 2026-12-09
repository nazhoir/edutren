import { useEffect, useState } from "react";
import { Alert, ScrollView, Text, TouchableOpacity, View } from "react-native";
import { ApiError, list, post } from "../lib/api";
import { styles } from "../lib/styles";

interface Approval {
  id: string;
  module_code: string;
  stage: string;
  status: string;
}

export default function ApprovalsScreen() {
  const [items, setItems] = useState<Approval[]>([]);

  async function refresh() {
    try {
      setItems(await list<Approval>("/approvals"));
    } catch (error) {
      Alert.alert("Persetujuan", error instanceof ApiError ? error.message : "Gagal memuat data.");
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function decide(id: string, decision: string) {
    try {
      await post(`/approvals/${id}/decide`, { decision });
      await refresh();
    } catch (error) {
      Alert.alert("Gagal", error instanceof ApiError ? error.message : "Gagal menyimpan keputusan.");
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Persetujuan</Text>
      {items.length === 0 && <Text style={styles.note}>Belum ada pengajuan.</Text>}
      {items.map((item) => (
        <View key={item.id} style={styles.card}>
          <Text style={styles.note}>{item.module_code}, {item.stage}, {item.status}</Text>
          {item.status === "PENDING" && (
            <TouchableOpacity style={styles.button} onPress={() => void decide(item.id, "APPROVED")}>
              <Text style={styles.buttonText}>Setujui</Text>
            </TouchableOpacity>
          )}
        </View>
      ))}
    </ScrollView>
  );
}
