import { describe, expect, it } from 'vitest';
import {
  describeRommError,
  isOfflineRommError,
  mergeLibraryCases,
  rommCaseId,
  rommGameToCaseInput,
  type RommGame,
  type RommLibrarySnapshot,
} from '@/lib/romm';
import { SYSTEMS, FALLBACK_SYSTEM } from '@/lib/systems';
import type { CaseInput } from '@/shelf/scene';

function game(overrides: Partial<RommGame> = {}): RommGame {
  return {
    id: 42,
    title: 'Shadow of the Colossus',
    sortTitle: 'shadow of the colossus',
    platformId: 7,
    platformSlug: 'ps2',
    platformFsSlug: 'ps2',
    platformName: 'PlayStation 2',
    systemId: 'ps2',
    description: 'A boy and his horse.',
    coverUrl: 'https://romm.example.com/assets/romm/resources/roms/ps2/42/cover/big.webp',
    coverSmallUrl: null,
    openUrl: 'https://romm.example.com/rom/42',
    sizeBytes: 123456,
    hasFileOnDisk: true,
    missingFromFs: false,
    hasMultipleFiles: false,
    genres: ['Action'],
    firstReleaseYear: 2005,
    userRating: 9,
    lastPlayed: null,
    ...overrides,
  };
}

function snapshot(games: RommGame[]): RommLibrarySnapshot {
  return {
    serverUrl: 'https://romm.example.com',
    serverVersion: '5.4.1',
    fetchedAt: '2026-12-18T00:00:00.000Z',
    truncated: false,
    platforms: [],
    games,
  };
}

describe('RomM case mapping', () => {
  it('maps a remote title onto the matching system geometry and cover', () => {
    const item = game();
    const mapped = rommGameToCaseInput(item);
    expect(mapped.gameId).toBe(rommCaseId(42));
    expect(mapped.system).toBe('ps2');
    expect(mapped.aspect).toBe(SYSTEMS['ps2']?.aspect);
    expect(mapped.depth).toBe(SYSTEMS['ps2']?.depth);
    expect(mapped.accent).toBe(SYSTEMS['ps2']?.accent);
    expect(mapped.faces.front?.path).toBe(item.coverUrl);
  });

  it('uses the PC fallback geometry for an unknown platform and no cover gracefully', () => {
    const mapped = rommGameToCaseInput(
      game({ id: 7, systemId: null, coverUrl: null, platformName: 'New Console' }),
    );
    expect(mapped.system).toBe(FALLBACK_SYSTEM.id);
    expect(mapped.aspect).toBe(FALLBACK_SYSTEM.aspect);
    expect(mapped.accent).toBe(FALLBACK_SYSTEM.accent);
    expect(mapped.faces).toEqual({});
  });

  it('merges remote entries beside local cases without mutating the local shelf', () => {
    const local: CaseInput[] = [
      {
        gameId: 'mock-0',
        title: 'Hades',
        system: 'pc',
        aspect: 0.7,
        depth: 0.14,
        accent: SYSTEMS['pc']!.accent,
        faces: {},
      },
    ];
    const merged = mergeLibraryCases(local, snapshot([game(), game({ id: 43, title: 'Ico' })]));
    expect(local).toHaveLength(1);
    expect(merged.map((c) => c.gameId)).toEqual(['mock-0', 'romm-42', 'romm-43']);
    expect(mergeLibraryCases(local, null)).toEqual(local);
  });
});

describe('RomM error states', () => {
  it('classifies offline, auth, scope, config and keychain failures', () => {
    expect(describeRommError('RomM is unreachable: connection failed').kind).toBe('offline');
    expect(describeRommError('RomM did not respond in time.').kind).toBe('offline');
    expect(isOfflineRommError(new Error('RomM is unreachable'))).toBe(true);
    expect(
      describeRommError('RomM rejected the token (401). Create a Client API Token').kind,
    ).toBe('auth');
    expect(describeRommError('RomM denied access (403). Missing scope').kind).toBe('scope');
    expect(describeRommError('RomM server URL is invalid: bad host').kind).toBe('config');
    expect(describeRommError('OS keychain error: locked').kind).toBe('secret');
    expect(describeRommError('RomM returned an error (500): boom').kind).toBe('server');
  });

  it('keeps a useful message for unknown thrown values', () => {
    expect(describeRommError('plain message')).toEqual({
      kind: 'server',
      message: 'plain message',
    });
    expect(describeRommError('')).toEqual({
      kind: 'server',
      message: 'Something went wrong while talking to RomM.',
    });
  });
});

describe('seeded system geometry', () => {
  it('has usable geometry and accents for every system', () => {
    for (const system of Object.values(SYSTEMS)) {
      expect(system.aspect).toBeGreaterThan(0);
      expect(system.depth).toBeGreaterThan(0);
      expect(system.accent).toMatch(/^#[0-9A-Fa-f]{6}$/);
    }
  });
});
