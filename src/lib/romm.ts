import { invoke, isTauri } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { CaseInput } from '@/shelf/scene';
import { caseSystemFor } from '@/lib/systems';

/** Mirrors `vitrine_core::romm` serialised types (camelCase). */
export interface RommPlatform {
  id: number;
  slug: string;
  fsSlug: string;
  name: string;
  displayName: string;
  romCount: number;
  systemId: string | null;
}

export interface RommGame {
  id: number;
  title: string;
  sortTitle: string;
  platformId: number;
  platformSlug: string;
  platformFsSlug: string;
  platformName: string;
  systemId: string | null;
  description: string | null;
  coverUrl: string | null;
  coverSmallUrl: string | null;
  openUrl: string;
  sizeBytes: number;
  hasFileOnDisk: boolean;
  missingFromFs: boolean;
  hasMultipleFiles: boolean;
  genres: string[];
  firstReleaseYear: number | null;
  userRating: number | null;
  lastPlayed: string | null;
}

export interface RommLibrarySnapshot {
  serverUrl: string;
  serverVersion: string | null;
  fetchedAt: string;
  truncated: boolean;
  platforms: RommPlatform[];
  games: RommGame[];
}

export interface RommStatus {
  configured: boolean;
  serverUrl: string | null;
  hasToken: boolean;
  cachedAt: string | null;
  cachedRomCount: number;
}

export interface RommConfigInput {
  serverUrl: string;
  token?: string;
}

export interface RommConnectionInput {
  serverUrl: string;
  token?: string;
}

export interface RommConnectionTest {
  serverVersion: string | null;
  romCount: number;
}

export type RommErrorKind = 'offline' | 'auth' | 'scope' | 'config' | 'secret' | 'server';

export interface RommErrorInfo {
  kind: RommErrorKind;
  message: string;
}

export const ROMM_CASE_PREFIX = 'romm-';

export function rommCaseId(id: number): string {
  return `${ROMM_CASE_PREFIX}${id}`;
}

export function rommAvailable(): boolean {
  if (typeof window === 'undefined') return false;
  return isTauri() || '__TAURI_INTERNALS__' in window;
}

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!rommAvailable()) {
    return Promise.reject(new Error('RomM settings are only available in the Vitrine desktop app.'));
  }
  return invoke<T>(command, args);
}

export const rommApi = {
  status: () => call<RommStatus>('romm_status'),
  saveConfig: (input: RommConfigInput) => call<RommStatus>('romm_save_config', { input }),
  disconnect: () => call<RommStatus>('romm_disconnect'),
  testConnection: (input: RommConnectionInput) =>
    call<RommConnectionTest>('romm_test_connection', { input }),
  syncLibrary: () => call<RommLibrarySnapshot>('romm_sync_library'),
  cachedLibrary: () => call<RommLibrarySnapshot | null>('romm_cached_library'),
};

/** Converts a remote RomM title into a shelf case beside local sources. */
export function rommGameToCaseInput(game: RommGame): CaseInput {
  const system = caseSystemFor(game.systemId);
  return {
    gameId: rommCaseId(game.id),
    title: game.title,
    system: system.id,
    aspect: system.aspect,
    depth: system.depth,
    accent: system.accent,
    faces: game.coverUrl
      ? {
          front: {
            path: game.coverUrl,
            width: 600,
            height: 900,
          },
        }
      : {},
  };
}

export function mergeLibraryCases(
  local: readonly CaseInput[],
  snapshot: RommLibrarySnapshot | null,
): CaseInput[] {
  if (!snapshot) return [...local];
  return [...local, ...snapshot.games.map(rommGameToCaseInput)];
}

/** Classifies backend errors into actionable UI states without leaking secrets. */
export function describeRommError(error: unknown): RommErrorInfo {
  const raw =
    error instanceof Error ? error.message : typeof error === 'string' ? error : String(error);
  const message = raw.trim() || 'Something went wrong while talking to RomM.';

  if (/unreachable|did not respond in time|timed out|network|connection failed/i.test(message)) {
    return { kind: 'offline', message };
  }
  if (/rejected the token|\(401\)|unauthorized/i.test(message)) {
    return { kind: 'auth', message };
  }
  if (/denied access|\(403\)|scope/i.test(message)) {
    return { kind: 'scope', message };
  }
  if (/server url is invalid|token is invalid|is required|connect a romm/i.test(message)) {
    return { kind: 'config', message };
  }
  if (/keychain/i.test(message)) {
    return { kind: 'secret', message };
  }
  return { kind: 'server', message };
}

export function isOfflineRommError(error: unknown): boolean {
  return describeRommError(error).kind === 'offline';
}

export async function openExternalUrl(url: string): Promise<void> {
  if (rommAvailable()) {
    await openUrl(url);
    return;
  }
  window.open(url, '_blank', 'noopener,noreferrer');
}
