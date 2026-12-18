/**
 * Physical case geometry and spine accents for seeded systems.
 *
 * These mirror `crates/core/migrations/0001_init.sql`: the same numbers drive
 * the shelf case and (later) the artwork pipeline. Unknown remote platforms use
 * the PC fallback so every title still lays out as a case.
 */
export interface SystemCaseInfo {
  id: string;
  label: string;
  name: string;
  aspect: number;
  depth: number;
  accent: string;
}

export const SYSTEMS: Record<string, SystemCaseInfo> = {
  ps2: {
    id: 'ps2',
    label: 'PS2',
    name: 'PlayStation 2',
    aspect: 0.7,
    depth: 0.14,
    accent: '#2F4858',
  },
  gamecube: {
    id: 'gamecube',
    label: 'GCN',
    name: 'GameCube',
    aspect: 0.95,
    depth: 0.16,
    accent: '#3D3A6B',
  },
  snes: {
    id: 'snes',
    label: 'SNES',
    name: 'Super Nintendo',
    aspect: 1.0,
    depth: 0.18,
    accent: '#6B4A3A',
  },
  gba: {
    id: 'gba',
    label: 'GBA',
    name: 'Game Boy Advance',
    aspect: 1.0,
    depth: 0.12,
    accent: '#4A5B3A',
  },
  switch: {
    id: 'switch',
    label: 'NSW',
    name: 'Nintendo Switch',
    aspect: 0.62,
    depth: 0.12,
    accent: '#7A2E2E',
  },
  ps1: {
    id: 'ps1',
    label: 'PS1',
    name: 'PlayStation',
    aspect: 0.95,
    depth: 0.14,
    accent: '#4A4A55',
  },
  n64: {
    id: 'n64',
    label: 'N64',
    name: 'Nintendo 64',
    aspect: 1.05,
    depth: 0.22,
    accent: '#7A6A3A',
  },
  nes: {
    id: 'nes',
    label: 'NES',
    name: 'Nintendo Entertainment System',
    aspect: 1.15,
    depth: 0.16,
    accent: '#6B6B6B',
  },
  genesis: {
    id: 'genesis',
    label: 'MD',
    name: 'Mega Drive / Genesis',
    aspect: 1.1,
    depth: 0.18,
    accent: '#2E3E52',
  },
  dreamcast: {
    id: 'dreamcast',
    label: 'DC',
    name: 'Dreamcast',
    aspect: 0.95,
    depth: 0.14,
    accent: '#5A3A2E',
  },
  gb: {
    id: 'gb',
    label: 'GB',
    name: 'Game Boy',
    aspect: 1.0,
    depth: 0.1,
    accent: '#5E6B4A',
  },
  // Existing schema id for Game Boy Color.
  gba_v2: {
    id: 'gba_v2',
    label: 'GBC',
    name: 'Game Boy Color',
    aspect: 1.0,
    depth: 0.1,
    accent: '#7A5E3A',
  },
  psp: {
    id: 'psp',
    label: 'PSP',
    name: 'PlayStation Portable',
    aspect: 0.95,
    depth: 0.14,
    accent: '#3A4A5E',
  },
  nds: {
    id: 'nds',
    label: 'NDS',
    name: 'Nintendo DS',
    aspect: 1.02,
    depth: 0.1,
    accent: '#4A4A6B',
  },
  wii: {
    id: 'wii',
    label: 'Wii',
    name: 'Wii',
    aspect: 0.7,
    depth: 0.14,
    accent: '#5E6B7A',
  },
  saturn: {
    id: 'saturn',
    label: 'SAT',
    name: 'Sega Saturn',
    aspect: 0.95,
    depth: 0.14,
    accent: '#5A4A5E',
  },
  pc: {
    id: 'pc',
    label: 'PC',
    name: 'PC',
    aspect: 0.7,
    depth: 0.14,
    accent: '#4B423A',
  },
};

export const FALLBACK_SYSTEM: SystemCaseInfo = SYSTEMS['pc']!;

/** Resolves a backend `system_id` to shelf geometry, with a PC fallback. */
export function caseSystemFor(systemId: string | null | undefined): SystemCaseInfo {
  if (!systemId) return FALLBACK_SYSTEM;
  return SYSTEMS[systemId] ?? FALLBACK_SYSTEM;
}
