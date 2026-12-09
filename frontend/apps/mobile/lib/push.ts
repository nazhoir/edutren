import * as Notifications from "expo-notifications";

// shortcut: FCM/APNs credentials are placeholders, set EXPO_PUBLIC_FCM_SENDER_ID and EXPO_PUBLIC_APNS_TEAM_ID before production.
const fcmSenderId = process.env.EXPO_PUBLIC_FCM_SENDER_ID ?? "";
const apnsTeamId = process.env.EXPO_PUBLIC_APNS_TEAM_ID ?? "";

export function pushConfigurationReady(): boolean {
  return fcmSenderId.length > 0 && apnsTeamId.length > 0;
}

export async function registerPushToken(): Promise<string | null> {
  if (!pushConfigurationReady()) return null;
  const permission = await Notifications.requestPermissionsAsync();
  if (!permission.granted) return null;
  const token = await Notifications.getExpoPushTokenAsync();
  return token.data;
}

Notifications.setNotificationHandler({
  handleNotification: async () => ({
    shouldShowAlert: true,
    shouldPlaySound: false,
    shouldSetBadge: false,
    shouldShowBanner: true,
    shouldShowList: true,
  }),
});
