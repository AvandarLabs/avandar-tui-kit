import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../check-released.sh', import.meta.url));
const REPOSITORY = 'AvandarLabs/avandar-tui-kit';
const COMMIT = 'c'.repeat(40);
const TAG = `repos/${REPOSITORY}/git/ref/tags/v0.2.0`;
const RELEASE = `repos/${REPOSITORY}/releases/tags/v0.2.0`;
// Like gh, it prints GitHub's answer also when that is an error.
const FAKE_GH = `#!/usr/bin/env bash
if [ "$1" = "api" ] && grep -qxF -- "$2" "$FAKE_FOUND"; then echo '{}'; exit 0; fi
echo '{"message":"an error"}'
echo "$FAKE_ERROR" >&2
exit 1
`;
const FAKE_CARGO = `#!/usr/bin/env bash
cat "$FAKE_METADATA"
`;
const OTHER_CRATE = { name: 'other', version: '9.9.9' };
const METADATA = { packages: [OTHER_CRATE, { name: 'avandar-tui-kit', version: '0.2.0' }] };

let scratch;

before(() => {
  scratch = mkdtempSync(path.join(tmpdir(), 'tuikit-released-'));
  [['gh', FAKE_GH], ['cargo', FAKE_CARGO]].forEach(([name, body]) => {
    writeFileSync(path.join(scratch, name), body);
    chmodSync(path.join(scratch, name), 0o755);
  });
});

after(() => rmSync(scratch, { recursive: true, force: true }));

function _runScript({
  found = [TAG, RELEASE],
  metadata = JSON.stringify(METADATA),
  error = 'gh: Not Found (HTTP 404)',
}) {
  const foundFile = path.join(scratch, 'found');
  const metadataFile = path.join(scratch, 'metadata.json');
  writeFileSync(foundFile, `${found.join('\n')}\n`);
  writeFileSync(metadataFile, metadata);
  return spawnSync(SCRIPT, [], {
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: `${scratch}:${process.env.PATH}`,
      FAKE_FOUND: foundFile,
      FAKE_ERROR: error,
      FAKE_METADATA: metadataFile,
      GITHUB_REPOSITORY: REPOSITORY,
      CI_COMMIT: COMMIT,
    },
  });
}

test('a version with its tag and its GitHub release passes', () => {
  const result = _runScript({});
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, 'v0.2.0 has its tag and its GitHub release\n');
});

[
  [[RELEASE], 'no tag'],
  [[TAG], 'no release'],
  [[], 'no tag and no release'],
].forEach(([found, missingParts]) => {
  test(`a version with ${missingParts} fails and says what to do`, () => {
    const result = _runScript({ found });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    assert.ok(result.stderr.includes(`check-released.sh: GitHub shows ${missingParts} for v0.2.0\n`), result.stderr);
    assert.match(result.stderr, /If avandar-tui-kit 0\.2\.0 is on crates\.io/);
    assert.ok(result.stderr.includes(`\n    gh release create v0.2.0 --target ${COMMIT}`), result.stderr);
    assert.match(result.stderr, /If it is not/);
  });
});

[
  [[], 'gh: Bad Gateway (HTTP 502)'],
  [[TAG], 'gh: Bad Gateway (HTTP 502)'],
  [[], 'error connecting to api.github.com'],
].forEach(([found, error]) => {
  test(`'${error}' with ${found.length} found is not taken for a missing release`, () => {
    const result = _runScript({ found, error });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    assert.ok(result.stderr.includes(error), result.stderr);
    assert.match(result.stderr, /cannot ask GitHub/);
    assert.match(result.stderr, /Run the failed job again/);
    assert.doesNotMatch(result.stderr, /gh release create|GitHub shows/);
  });
});

[
  ['the crate is not there', JSON.stringify({ packages: [OTHER_CRATE] })],
  ['cargo prints nothing', ''],
].forEach(([name, metadata]) => {
  test(`an unknown version fails when ${name}`, () => {
    const result = _runScript({ metadata });
    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    assert.match(result.stderr, /cannot read the version of avandar-tui-kit/);
  });
});
