import { useCallback, useEffect, useRef, useState } from 'react';
import {
  describeRommError,
  rommApi,
  rommAvailable,
  type RommConfigInput,
  type RommConnectionTest,
  type RommErrorInfo,
  type RommLibrarySnapshot,
  type RommStatus,
} from '@/lib/romm';

export interface RommState {
  available: boolean;
  loading: boolean;
  busy: boolean;
  status: RommStatus | null;
  library: RommLibrarySnapshot | null;
  stale: boolean;
  error: RommErrorInfo | null;
  notice: string | null;
}

function initialState(available: boolean): RommState {
  return {
    available,
    loading: available,
    busy: false,
    status: null,
    library: null,
    stale: false,
    error: null,
    notice: null,
  };
}

function syncNotice(snapshot: RommLibrarySnapshot): string {
  const titles = snapshot.games.length;
  const platforms = snapshot.platforms.length;
  return `Synced ${titles} ${titles === 1 ? 'title' : 'titles'} across ${platforms} ${
    platforms === 1 ? 'platform' : 'platforms'
  }.`;
}

/**
 * Offline-first RomM state: the cached snapshot appears immediately, then a
 * background sync refreshes it. A failed refresh keeps the cache and marks it
 * stale instead of clearing the shelf.
 */
export function useRomm() {
  const available = rommAvailable();
  const [state, setState] = useState<RommState>(() => initialState(available));
  const mounted = useRef(true);

  const syncLibrary = useCallback(async (): Promise<boolean> => {
    setState((s) => ({ ...s, busy: true, error: null, notice: null }));
    try {
      const library = await rommApi.syncLibrary();
      const status = await rommApi.status().catch(() => null);
      if (!mounted.current) return false;
      setState((s) => ({
        ...s,
        library,
        status: status ?? s.status,
        stale: false,
        busy: false,
        error: null,
        notice: syncNotice(library),
      }));
      return true;
    } catch (error) {
      if (!mounted.current) return false;
      setState((s) => ({
        ...s,
        busy: false,
        stale: s.library !== null,
        error: describeRommError(error),
      }));
      return false;
    }
  }, []);

  const saveConfig = useCallback(
    async (input: RommConfigInput): Promise<boolean> => {
      setState((s) => ({ ...s, busy: true, error: null, notice: null }));
      try {
        const status = await rommApi.saveConfig(input);
        if (!mounted.current) return false;
        setState((s) => ({
          ...s,
          status,
          library: status.cachedAt ? s.library : null,
          stale: Boolean(status.cachedAt && s.library),
          busy: false,
          error: null,
        }));
        await syncLibrary();
        return true;
      } catch (error) {
        if (!mounted.current) return false;
        setState((s) => ({
          ...s,
          busy: false,
          error: describeRommError(error),
        }));
        return false;
      }
    },
    [syncLibrary],
  );

  const testConnection = useCallback(
    async (serverUrl: string, token?: string): Promise<RommConnectionTest | null> => {
      setState((s) => ({ ...s, busy: true, error: null, notice: null }));
      try {
        const result = await rommApi.testConnection({ serverUrl, token });
        if (!mounted.current) return null;
        const version = result.serverVersion ? `RomM ${result.serverVersion}` : 'RomM';
        const titles = result.romCount === 1 ? 'title' : 'titles';
        setState((s) => ({
          ...s,
          busy: false,
          error: null,
          notice: `Connected to ${version} · ${result.romCount} ${titles}.`,
        }));
        return result;
      } catch (error) {
        if (!mounted.current) return null;
        setState((s) => ({
          ...s,
          busy: false,
          error: describeRommError(error),
        }));
        return null;
      }
    },
    [],
  );

  const disconnect = useCallback(async (): Promise<boolean> => {
    setState((s) => ({ ...s, busy: true, error: null, notice: null }));
    try {
      const status = await rommApi.disconnect();
      if (!mounted.current) return false;
      setState((s) => ({
        ...s,
        status,
        library: null,
        stale: false,
        busy: false,
        error: null,
        notice: 'Disconnected from RomM.',
      }));
      return true;
    } catch (error) {
      if (!mounted.current) return false;
      setState((s) => ({
        ...s,
        busy: false,
        error: describeRommError(error),
      }));
      return false;
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    if (!available) {
      setState(initialState(false));
      return;
    }

    let cancelled = false;
    void (async () => {
      try {
        const [status, cached] = await Promise.all([
          rommApi.status(),
          rommApi.cachedLibrary(),
        ]);
        if (cancelled || !mounted.current) return;
        setState((s) => ({
          ...s,
          status,
          library: cached,
          loading: false,
          stale: Boolean(cached && status.serverUrl && cached.serverUrl !== status.serverUrl),
        }));
        if (status.configured) {
          await syncLibrary();
        }
      } catch (error) {
        if (cancelled || !mounted.current) return;
        setState((s) => ({
          ...s,
          loading: false,
          error: describeRommError(error),
        }));
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [available, syncLibrary]);

  useEffect(
    () => () => {
      mounted.current = false;
    },
    [],
  );

  return {
    ...state,
    syncLibrary,
    saveConfig,
    testConnection,
    disconnect,
  };
}
