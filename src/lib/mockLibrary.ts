import type { CaseInput } from '@/shelf/scene';
import { SYSTEMS, caseSystemFor } from '@/lib/systems';

/**
 * Placeholder library so the shelf can be built and reviewed before any
 * backend exists. Deleted in M1 when `list_games` lands.
 */

export { SYSTEMS };

const TITLES: ReadonlyArray<[string, string]> = [
  ['ps2', 'Silent Hill 2'],
  ['pc', 'Disco Elysium'],
  ['gamecube', 'Metroid Prime'],
  ['snes', 'Chrono Trigger'],
  ['switch', 'Hollow Knight'],
  ['gba', 'Golden Sun'],
  ['ps2', 'Shadow of the Colossus'],
  ['pc', 'Hades'],
  ['gamecube', 'F-Zero GX'],
  ['snes', 'Super Metroid'],
  ['switch', 'Outer Wilds'],
  ['gba', 'Advance Wars'],
  ['ps2', 'Katamari Damacy'],
  ['pc', 'Signalis'],
  ['gamecube', 'Paper Mario'],
  ['snes', 'Earthbound'],
  ['switch', 'Celeste'],
  ['gba', 'Fire Emblem'],
  ['ps2', 'Ico'],
  ['pc', 'Pentiment'],
  ['gamecube', 'Wind Waker'],
  ['snes', 'Secret of Mana'],
  ['switch', 'Tunic'],
  ['gba', 'Mario Kart'],
];

export const MOCK_LIBRARY: CaseInput[] = TITLES.map(([systemKey, title], index) => {
  const system = caseSystemFor(systemKey);
  return {
    gameId: `mock-${index}`,
    title,
    system: system.id,
    aspect: system.aspect,
    depth: system.depth,
    accent: system.accent,
    faces: {},
  };
});
