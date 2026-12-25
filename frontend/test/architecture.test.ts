// @vitest-environment node
// Layers from docs/architecture/technical-architecture.md: imports only point downwards.
import { readdirSync, readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { expect, it } from 'vitest';

const rank: Record<string, number> = {
  shared: 0,
  api: 0,
  entities: 1,
  features: 2,
  pages: 3,
};
const layerRank = (path: string) => rank[path.split('/')[1] ?? ''] ?? 4;

// shortcut: relative imports only and no cycle detection; extend when path aliases or many modules exist.
function violations(file: string, source: string): string[] {
  const imports = source.matchAll(
    /(?:\bfrom\s*|\bimport\s*\(?\s*)['"](\.[^'"]*)['"]/g,
  );
  return [...imports].flatMap(([, specifier = '']) => {
    const target = posix.join(posix.dirname(file), specifier);
    return layerRank(target) > layerRank(file)
      ? [
          `${file}: layer violation importing "${specifier}". Imports only go downwards (app > pages > features > entities > shared/api): move the shared code into a lower layer.`,
        ]
      : [];
  });
}

it('keeps frontend layer direction', () => {
  const files = readdirSync('src', { recursive: true, encoding: 'utf8' })
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => posix.join('src', name));
  expect(files.length).toBeGreaterThan(0);
  expect(
    files.flatMap((file) => violations(file, readFileSync(file, 'utf8'))),
  ).toEqual([]);
});

it('detects upward imports', () => {
  expect(
    violations('src/shared/a.ts', "import { b } from '../features/b';"),
  ).toHaveLength(1);
  expect(
    violations('src/entities/a.ts', "await import('../App')"),
  ).toHaveLength(1);
  expect(
    violations('src/features/a.ts', "import { b } from '../shared/b';"),
  ).toEqual([]);
});
