import { Platform } from 'quasar';
import { isTauri } from '@tauri-apps/api/core';

/**
 * Whether the app runs as the native desktop build (Tauri on Linux/macOS/Windows),
 * as opposed to the mobile app or an ordinary browser.
 */
export const isNativeDesktop = (): boolean => isTauri() && Platform.is.desktop;
