import { useLocalSearchParams } from "expo-router";
import { SduiScreen } from "../../components/SduiScreen";

export default function SduiRoute() {
  const params = useLocalSearchParams<{ key?: string | string[]; id?: string }>();
  const key = Array.isArray(params.key) ? params.key[0] : params.key;
  return <SduiScreen screenKey={key ?? ""} itemId={params.id} />;
}
