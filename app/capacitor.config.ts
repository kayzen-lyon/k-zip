import type { CapacitorConfig } from '@capacitor/cli'

// L'application embarque tout : aucune adresse distante, aucun trafic en clair.
const config: CapacitorConfig = {
  appId: 'com.kayzenlyon.kzip',
  appName: 'K. Zip',
  webDir: 'dist-mobile',
  backgroundColor: '#ffffff',
  server: { androidScheme: 'https', iosScheme: 'capacitor', cleartext: false },
  android: { allowMixedContent: false, webContentsDebuggingEnabled: false },
  ios: { contentInset: 'never', webContentsDebuggingEnabled: false },
}

export default config
