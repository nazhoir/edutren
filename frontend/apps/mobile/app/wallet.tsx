import { useEffect, useState } from "react";
import { Alert, ScrollView, Text, TextInput, TouchableOpacity, View } from "react-native";
import { ApiError, list, post } from "../lib/api";
import { styles } from "../lib/styles";

interface Wallet {
  id: string;
  balance_minor: number;
  card_uid: string | null;
  status: string;
}

export default function WalletScreen() {
  const [wallets, setWallets] = useState<Wallet[]>([]);
  const [amount, setAmount] = useState("");

  async function refresh() {
    try {
      setWallets(await list<Wallet>("/wallet"));
    } catch (error) {
      Alert.alert("Dompet", error instanceof ApiError ? error.message : "Gagal memuat dompet.");
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  async function topup(walletId: string) {
    try {
      await post(`/wallet/${walletId}/topup`, { amount_minor: Number(amount) });
      await refresh();
    } catch (error) {
      Alert.alert("Top up gagal", error instanceof ApiError ? error.message : "Gagal menambah saldo.");
    }
  }

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Dompet Cashless</Text>
      <TextInput
        style={styles.input}
        placeholder="Jumlah top up (sen)"
        value={amount}
        onChangeText={setAmount}
        keyboardType="numeric"
      />
      {wallets.length === 0 && <Text style={styles.note}>Belum ada dompet.</Text>}
      {wallets.map((wallet) => (
        <View key={wallet.id} style={styles.card}>
          <Text style={styles.note}>Saldo: {wallet.balance_minor} sen</Text>
          <Text style={styles.note}>Status: {wallet.status}</Text>
          <TouchableOpacity style={styles.button} onPress={() => void topup(wallet.id)}>
            <Text style={styles.buttonText}>Top Up</Text>
          </TouchableOpacity>
        </View>
      ))}
    </ScrollView>
  );
}
