import { useState } from "react";
import { Alert, ScrollView, Text, TextInput, TouchableOpacity, View } from "react-native";
import * as ImagePicker from "expo-image-picker";
import { ApiError, list, post, request } from "../lib/api";
import { styles } from "../lib/styles";

interface Claim {
  id: string;
  amount_minor: number;
  receipt_key: string;
  status: string;
}

export default function ExpensesScreen() {
  const [employeeId, setEmployeeId] = useState("");
  const [amount, setAmount] = useState("");
  const [claims, setClaims] = useState<Claim[]>([]);
  const [busy, setBusy] = useState(false);

  async function refresh() {
    try {
      setClaims(await list<Claim>("/expenses"));
    } catch (error) {
      Alert.alert("Klaim", error instanceof ApiError ? error.message : "Gagal memuat klaim.");
    }
  }

  async function attachReceipt() {
    const result = await ImagePicker.launchImageLibraryAsync({ quality: 0.7 });
    if (!result.canceled && result.assets[0]) {
      setReceiptKey(result.assets[0].uri);
    }
  }

  const [receiptKey, setReceiptKey] = useState("");

  async function submit() {
    setBusy(true);
    try {
      await post("/expenses", {
        employee_id: employeeId.trim(),
        amount_minor: Number(amount),
        receipt_key: receiptKey || "manual-entry",
      });
      await refresh();
    } catch (error) {
      Alert.alert("Klaim gagal", error instanceof ApiError ? error.message : "Gagal mengirim klaim.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container} onLayout={() => void refresh()}>
      <Text style={styles.title}>Klaim Nota</Text>
      <TextInput style={styles.input} placeholder="ID Pegawai" value={employeeId} onChangeText={setEmployeeId} />
      <TextInput style={styles.input} placeholder="Jumlah (sen)" value={amount} onChangeText={setAmount} keyboardType="numeric" />
      <TouchableOpacity style={styles.button} onPress={() => void attachReceipt()}>
        <Text style={styles.buttonText}>Pilih Foto Nota</Text>
      </TouchableOpacity>
      {claims.map((claim) => (
        <View key={claim.id} style={styles.card}>
          <Text style={styles.note}>{claim.receipt_key}</Text>
          <Text style={styles.note}>{claim.amount_minor} sen, {claim.status}</Text>
        </View>
      ))}
      <TouchableOpacity style={styles.button} onPress={() => void submit()} disabled={busy}>
        <Text style={styles.buttonText}>Kirim Klaim</Text>
      </TouchableOpacity>
    </ScrollView>
  );
}
