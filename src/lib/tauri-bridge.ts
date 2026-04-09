/**
 * Tauri bridge - provides window.electron API when running in Tauri
 * so the same frontend code works for both Electron and Tauri
 */
import { invoke } from '@tauri-apps/api/core';
import { listen, once } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-shell';

declare global {
  interface Window {
    electron?: {
      ipcRenderer: {
        invoke: (channel: string, ...args: unknown[]) => Promise<unknown>;
        on: (channel: string, callback: (...args: unknown[]) => void) => () => void;
        once: (channel: string, callback: (...args: unknown[]) => void) => void;
        off: (channel: string, callback?: (...args: unknown[]) => void) => void;
      };
      platform: string;
      openExternal: (url: string) => Promise<void>;
      isDev: boolean;
    };
    __TAURI_INTERNALS__?: unknown;
  }
}

function getPlatform(): string {
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes('win')) return 'win32';
  if (ua.includes('mac')) return 'darwin';
  return 'linux';
}

export function initTauriBridge(): void {
  if (typeof window === 'undefined') return;
  // Check for Tauri environment
  if (!('__TAURI_INTERNALS__' in window) && !('__TAURI__' in window)) return;

  const platform = getPlatform();

  window.electron = {
    ipcRenderer: {
      invoke: async (channel: string, ...args: unknown[]): Promise<unknown> => {
        return invoke('ipc_invoke', {
          channel,
          args: args.length > 0 ? args : undefined,
        });
      },
      on: (channel: string, callback: (...args: unknown[]) => void) => {
        let unlisten: (() => void) | null = null;
        listen(channel, (event: { payload: unknown }) => {
          callback(event.payload);
        }).then((fn) => {
          unlisten = fn;
        });
        return () => {
          unlisten?.();
        };
      },
      once: (channel: string, callback: (...args: unknown[]) => void) => {
        once(channel, (event: { payload: unknown }) => {
          callback(event.payload);
        });
      },
      off: () => {
        // Tauri event unlisten handled per subscription
      },
    },
    platform,
    openExternal: (url: string) => open(url),
    isDev: import.meta.env.DEV,
  };
}
