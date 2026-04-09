// Tauri API wrapper for ClawX
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-shell';
import { readTextFile, writeTextFile, readDir } from '@tauri-apps/plugin-fs';

// Basic commands
export async function greet(name: string): Promise<string> {
  return await invoke('greet', { name });
}

export async function openClawDirectory(): Promise<void> {
  const appDataDir = await getAppDataDir();
  await open(appDataDir);
}

export async function executeCommand(command: string, args: string[]): Promise<string> {
  return await invoke('execute_command', { command, args });
}

// File system commands
export async function readFile(path: string): Promise<string> {
  return await readTextFile(path);
}

export async function writeFile(path: string, content: string): Promise<void> {
  return await writeTextFile(path, content);
}

export async function listDirectory(path: string): Promise<any[]> {
  return await readDir(path);
}

// Gateway commands
export async function startGateway(): Promise<string> {
  return await invoke('start_gateway');
}

export async function stopGateway(): Promise<string> {
  return await invoke('stop_gateway');
}

export async function getGatewayStatus(): Promise<string> {
  return await invoke('get_gateway_status');
}

// Utility commands
export async function getAppDataDir(): Promise<string> {
  return await invoke('get_app_data_dir');
}

export async function getHomeDir(): Promise<string> {
  return await invoke('get_home_dir');
}

// Check if running in Tauri environment
export function isTauri(): boolean {
  return typeof window !== 'undefined' && typeof (window as any).__TAURI__ !== 'undefined';
}