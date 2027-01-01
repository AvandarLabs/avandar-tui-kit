import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../check-features.sh', import.meta.url));
const MANIFEST = fileURLToPath(
  new URL('../../../crates/avandar-tui-widgets/Cargo.toml', import.meta.url),
);
const METADATA = {
  packages: [
    { name: 'avandar-tui-widgets', manifest_path: MANIFEST, publish: null, features: {} },
  ],
};
const EXPECTED_TREE = [
  'avandar-tui-widgets v0.1.0 (/workspace)',
  'crossterm v0.29.0',
  'ratatui v0.30.2',
  'unicode-segmentation v1.13.3',
];
const FAKE_CARGO = `#!/usr/bin/env bash
case "$1" in
  metadata) printf '%s\\n' "$FAKE_METADATA" ;;
  tree) printf '%s\\n' "$FAKE_TREE" ;;
esac
`;

let binDirectory;

before(() => {
  binDirectory = mkdtempSync(path.join(tmpdir(), 'tuikit-features-'));
  const cargo = path.join(binDirectory, 'cargo');
  writeFileSync(cargo, FAKE_CARGO);
  chmodSync(cargo, 0o755);
});

after(() => rmSync(binDirectory, { recursive: true, force: true }));

function checkFeatures(treeLines) {
  return spawnSync(SCRIPT, [], {
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: `${binDirectory}:${process.env.PATH}`,
      FAKE_METADATA: JSON.stringify(METADATA),
      FAKE_TREE: treeLines.join('\n'),
    },
  });
}

test('a tree with only the three allowed dependencies is accepted', () => {
  const result = checkFeatures(EXPECTED_TREE);
  assert.equal(result.status, 0, result.stderr);
});

test('a dependency that is not behind a feature is refused and named', () => {
  const result = checkFeatures([...EXPECTED_TREE, 'walkdir v2.5.0']);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /walkdir/);
});
