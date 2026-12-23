import { invoke } from '@tauri-apps/api/core';

export interface DesktopInfo {
  os: string;
  arch: string;
  version: string;
  hasBloodCli: boolean;
  bloodCliPath: string | null;
  bloodCliVersion: string | null;
}

export interface BloodCliOutput {
  exitCode: number;
  stdout: string;
  stderr: string;
  cliPath: string;
}

export interface LocalArchivePayload {
  path: string;
  name: string;
  size: number;
  base64: string;
}

export function isTauriDesktop(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function decodeBase64ToBytes(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

export async function getDesktopInfo(): Promise<DesktopInfo | null> {
  if (!isTauriDesktop()) return null;
  try {
    return await invoke<DesktopInfo>('get_desktop_info');
  } catch {
    return null;
  }
}

export async function getLaunchFiles(): Promise<string[]> {
  if (!isTauriDesktop()) return [];
  try {
    return await invoke<string[]>('get_launch_files');
  } catch {
    return [];
  }
}

export async function readLocalArchive(path: string): Promise<LocalArchivePayload | null> {
  if (!isTauriDesktop()) return null;
  return invoke<LocalArchivePayload>('read_local_archive', { path });
}

export async function runBloodCli(args: string[]): Promise<BloodCliOutput> {
  if (!isTauriDesktop()) {
    throw new Error('Le CLI natif Blood 0.0.19 est uniquement disponible dans l’application desktop BloodyRAR.');
  }
  return invoke<BloodCliOutput>('run_blood_cli', { args });
}
