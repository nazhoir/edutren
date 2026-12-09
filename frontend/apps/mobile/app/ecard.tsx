import { useEffect, useState } from "react";
import { Alert, ScrollView, Text, View } from "react-native";
import { ApiError, list } from "../lib/api";
import { styles } from "../lib/styles";

interface Card {
  id: string;
  holder_name: string;
  card_uid: string | null;
  qr_payload: string;
  status: string;
}

export default function ECardScreen() {
  const [cards, setCards] = useState<Card[]>([]);

  useEffect(() => {
    list<Card>("/id_cards")
      .then(setCards)
      .catch((error: unknown) =>
        Alert.alert("E-Card", error instanceof ApiError ? error.message : "Gagal memuat kartu."),
      );
  }, []);

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>E-Card</Text>
      {cards.length === 0 && <Text style={styles.note}>Belum ada kartu aktif.</Text>}
      {cards.map((card) => (
        <View key={card.id} style={styles.card}>
          <Text style={styles.title}>{card.holder_name}</Text>
          <Text style={styles.note}>UID: {card.card_uid ?? "-"}</Text>
          <Text style={styles.note}>QR: {card.qr_payload}</Text>
          <Text style={styles.note}>Status: {card.status}</Text>
        </View>
      ))}
    </ScrollView>
  );
}
