import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { decideRelease, parseArguments } from '../release_decision.mjs';

const SCRIPT = fileURLToPath(new URL('../release_decision.mjs', import.meta.url));
const REPOSITORY = 'AvandarLabs/avandar-tui-kit';
const COMMIT = 'c'.repeat(40);
const TREE = 't'.repeat(40);

function _createReleasePull(changes = {}) {
  return {
    number: 12,
    merged_at: '2026-01-02T03:04:05Z',
    merge_commit_sha: COMMIT,
    user: { login: 'github-actions[bot]' },
    head: { ref: 'release-plz-2026-01-02T00-00-00Z', repo: { full_name: REPOSITORY } },
    base: { ref: 'main' },
    ...changes,
  };
}

function _createFacts(changes = {}) {
  return {
    enabled: 'true',
    ciEvent: 'push',
    ciBranch: 'main',
    ciConclusion: 'success',
    commit: COMMIT,
    repository: REPOSITORY,
    parents: '2',
    commitTree: TREE,
    branchTree: TREE,
    isTagged: 'false',
    pulls: [_createReleasePull()],
    ...changes,
  };
}

test('the merged release pull request publishes', () => {
  assert.deepEqual(decideRelease(_createFacts()), {
    shouldPublish: true,
    reason: 'release pull request #12 was merged',
  });
});

test('a squashed release publishes though main moved on in between', () => {
  const decision = decideRelease(_createFacts({ parents: '1', branchTree: 'u'.repeat(40) }));
  assert.equal(decision.shouldPublish, true);
});

const REFUSED = [
  ['releases are off', { enabled: 'false' }, /turned off/],
  ['the variable was never set', { enabled: '' }, /turned off/],
  ['the variable holds something else', { enabled: 'TRUE' }, /turned off/],
  ['CI ran for a pull request', { ciEvent: 'pull_request' }, /push to main/],
  ['CI ran on another branch', { ciBranch: 'release-plz-1' }, /push to main/],
  ['CI failed', { ciConclusion: 'failure' }, /did not succeed/],
  ['CI was cancelled', { ciConclusion: 'cancelled' }, /did not succeed/],
  ['an ordinary push', { pulls: [] }, /no release pull request/],
  [
    'an ordinary pull request was merged',
    { pulls: [_createReleasePull({ head: { ref: 'feat/x', repo: { full_name: REPOSITORY } } })] },
    /no release pull request/,
  ],
  [
    'someone else used the branch name',
    { pulls: [_createReleasePull({ user: { login: 'someone' } })] },
    /no release pull request/,
  ],
  [
    'the branch is in a copy of the repository',
    {
      pulls: [
        _createReleasePull({ head: { ref: 'release-plz-1', repo: { full_name: 'someone/copy' } } }),
      ],
    },
    /no release pull request/,
  ],
  [
    'the release branch went into another branch',
    { pulls: [_createReleasePull({ base: { ref: 'next' } })] },
    /no release pull request/,
  ],
  [
    'the pull request is still open',
    { pulls: [_createReleasePull({ merged_at: null })] },
    /not the merge commit/,
  ],
  [
    'a later commit names the pull request',
    { pulls: [_createReleasePull({ merge_commit_sha: 'd'.repeat(40) })] },
    /not the merge commit/,
  ],
  [
    'a second pull request is behind the commit',
    {
      pulls: [
        _createReleasePull({ number: 11, head: { ref: 'feat/x', repo: { full_name: REPOSITORY } } }),
        _createReleasePull(),
      ],
    },
    /more than one pull request/,
  ],
  ['main moved on before a merge commit', { branchTree: 'u'.repeat(40) }, /different files/],
  ['the trees are unknown', { commitTree: '', branchTree: '' }, /different files/],
  ['the version was tagged before', { isTagged: 'true' }, /has a tag already/],
  ['nobody knows whether the version is tagged', { isTagged: '' }, /has a tag already/],
];

REFUSED.forEach(([name, changes, reason]) => {
  test(`nothing is published when ${name}`, () => {
    const decision = decideRelease(_createFacts(changes));
    assert.equal(decision.shouldPublish, false);
    assert.match(decision.reason, reason);
  });
});

test('every argument is required', () => {
  assert.throws(() => parseArguments(['--enabled', 'true']), /missing --ci-event/);
  assert.throws(() => parseArguments(['--enabled']), /needs a value/);
  assert.throws(() => parseArguments(['--force', 'true']), /unknown argument '--force'/);
});

function _runDecisionCommand(input, script = SCRIPT) {
  const facts = [
    '--enabled', 'true', '--ci-event', 'push', '--ci-branch', 'main',
    '--ci-conclusion', 'success', '--commit', COMMIT, '--repository', REPOSITORY,
    '--parents', '2', '--commit-tree', TREE, '--branch-tree', TREE,
    '--is-tagged', 'false', '--pulls', '-',
  ];
  return spawnSync(process.execPath, [script, ...facts], { input, encoding: 'utf8' });
}

test('the command prints one line of JSON', () => {
  const result = _runDecisionCommand(JSON.stringify([_createReleasePull()]));
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), {
    shouldPublish: true,
    reason: 'release pull request #12 was merged',
  });
});

test('the command answers through a symbolic link too', (testContext) => {
  const directory = mkdtempSync(path.join(tmpdir(), 'tuikit-decision-'));
  testContext.after(() => rmSync(directory, { recursive: true, force: true }));
  const link = path.join(directory, 'decide.mjs');
  symlinkSync(SCRIPT, link);
  const result = _runDecisionCommand('[]', link);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /"shouldPublish":false/);
});

test('an answer that is not a list is an error and publishes nothing', () => {
  const result = _runDecisionCommand('{"message":"Not Found"}');
  assert.equal(result.status, 2);
  assert.equal(result.stdout, '');
  assert.match(result.stderr, /not a list/);
});
