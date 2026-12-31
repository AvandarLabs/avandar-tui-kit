import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SCRIPT = fileURLToPath(new URL('../decide-release.sh', import.meta.url));
const WORKFLOW = fileURLToPath(new URL('../../../.github/workflows/release.yml', import.meta.url));
const REPOSITORY = 'AvandarLabs/avandar-tui-kit';
const FAKE_GH = `#!/usr/bin/env bash
case "$2" in
  */pulls) cat "$FAKE_PULLS" ;;
  */git/commits/*) git rev-parse "\${2##*/}^{tree}" ;;
  *) echo "unexpected request: $2" >&2; exit 1 ;;
esac
`;
const FAKE_CARGO = `#!/usr/bin/env bash
cat "$FAKE_METADATA"
`;
// Stands in for the rule. It reads its input so that the script can write it.
const FAKE_NODE = `#!/usr/bin/env bash
cat >/dev/null
printf '%s' "$FAKE_DECISION"
`;
const OTHER_CRATE = { name: 'other', version: '9.9.9' };
const METADATA = { packages: [{ name: 'avandar-tui-kit', version: '0.2.0' }, OTHER_CRATE] };
// Nothing in the settings of whoever runs the tests, such as signing, applies.
const GIT_ENVIRONMENT = { GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };

let scratch;
let repository;
let releaseBranchCommit;
let mergeCommit;

function _git(...gitArguments) {
  const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
  return execFileSync('git', [...identity, ...gitArguments], {
    cwd: repository,
    encoding: 'utf8',
    env: { ...process.env, ...GIT_ENVIRONMENT },
  }).trim();
}

function _commitFile(name) {
  writeFileSync(path.join(repository, name), name);
  _git('add', '.');
  _git('commit', '-q', '-m', name);
  return _git('rev-parse', 'HEAD');
}

before(() => {
  scratch = mkdtempSync(path.join(tmpdir(), 'tuikit-release-'));
  repository = path.join(scratch, 'repository');
  mkdirSync(repository);
  mkdirSync(path.join(scratch, 'bin'));
  mkdirSync(path.join(scratch, 'fake-rule'));
  [
    ['bin/gh', FAKE_GH],
    ['bin/cargo', FAKE_CARGO],
    ['fake-rule/node', FAKE_NODE],
  ].forEach(([name, body]) => {
    const file = path.join(scratch, name);
    writeFileSync(file, body);
    chmodSync(file, 0o755);
  });
  _git('init', '-q', '-b', 'main');
  _commitFile('first');
  _git('checkout', '-q', '-b', 'release-plz-1');
  releaseBranchCommit = _commitFile('version');
  _git('checkout', '-q', 'main');
  _git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  mergeCommit = _git('rev-parse', 'HEAD');
});

after(() => rmSync(scratch, { recursive: true, force: true }));

/** Writes what the fake tools answer with, and an empty output file. */
function _writeScriptFiles({ pulls, metadata }) {
  const files = {
    pullsFile: path.join(scratch, 'pulls.json'),
    metadataFile: path.join(scratch, 'metadata.json'),
    outputFile: path.join(scratch, 'output'),
  };
  writeFileSync(files.pullsFile, JSON.stringify(pulls));
  writeFileSync(files.metadataFile, metadata);
  writeFileSync(files.outputFile, '');
  return files;
}

/** Runs the script. `fakeDecision` replaces what the rule prints. */
function _runScript({
  commit = mergeCommit,
  pulls,
  enabled = 'true',
  metadata = JSON.stringify(METADATA),
  fakeDecision,
  environment = {},
}) {
  const directories = fakeDecision === undefined ? ['bin'] : ['fake-rule', 'bin'];
  const { pullsFile, metadataFile, outputFile } = _writeScriptFiles({ pulls, metadata });
  const result = spawnSync(SCRIPT, [], {
    cwd: repository,
    encoding: 'utf8',
    env: {
      ...process.env,
      PATH: [...directories.map((name) => path.join(scratch, name)), process.env.PATH].join(':'),
      FAKE_DECISION: fakeDecision ?? '',
      FAKE_PULLS: pullsFile,
      FAKE_METADATA: metadataFile,
      GITHUB_OUTPUT: outputFile,
      GITHUB_REPOSITORY: REPOSITORY,
      RELEASES_ENABLED: enabled,
      CI_EVENT: 'push',
      CI_BRANCH: 'main',
      CI_CONCLUSION: 'success',
      CI_COMMIT: commit,
      ...environment,
    },
  });
  return { result, output: readFileSync(outputFile, 'utf8') };
}

function _decide(changes) {
  const { result, output } = _runScript(changes);
  assert.equal(result.status, 0, result.stderr);
  return { decision: JSON.parse(result.stdout), output };
}

function _createReleasePull() {
  return {
    number: 7,
    merged_at: '2026-01-02T03:04:05Z',
    merge_commit_sha: mergeCommit,
    user: { login: 'github-actions[bot]' },
    head: { ref: 'release-plz-1', sha: releaseBranchCommit, repo: { full_name: REPOSITORY } },
    base: { ref: 'main' },
  };
}

test('the merge of the release pull request is published', () => {
  const { decision, output } = _decide({ pulls: [_createReleasePull()] });
  assert.deepEqual(decision, { shouldPublish: true, reason: 'release pull request #7 was merged' });
  assert.equal(output, 'should_publish=true\nis_enabled=true\n');
});

test('an ordinary push is not published', () => {
  const { decision, output } = _decide({ pulls: [] });
  assert.match(decision.reason, /no release pull request/);
  assert.equal(output, 'should_publish=false\nis_enabled=true\n');
});

['', 'false', 'TRUE', 'True', ' true'].forEach((enabled) => {
  test(`releases are off when the variable is '${enabled}'`, () => {
    const { output } = _decide({ pulls: [_createReleasePull()], enabled });
    assert.equal(output, 'should_publish=false\nis_enabled=false\n');
  });
});

[
  [{ CI_EVENT: 'pull_request' }, /push to main/],
  [{ CI_BRANCH: 'other' }, /push to main/],
  [{ CI_CONCLUSION: 'failure' }, /did not succeed/],
].forEach(([environment, reason]) => {
  test(`the script passes ${Object.keys(environment)[0]} on to the rule`, () => {
    const { decision, output } = _decide({ pulls: [_createReleasePull()], environment });
    assert.match(decision.reason, reason);
    assert.equal(output, 'should_publish=false\nis_enabled=true\n');
  });
});

function _readJob(name) {
  const [, textFromJob] = readFileSync(WORKFLOW, 'utf8').split(`\n  ${name}:\n`);
  return textFromJob.split(/\n  \S+:\n/)[0];
}

// A job needs both. The script's answer is exact, while GitHub would take TRUE
// for true. The variable is read again when a failed job is run again, while the
// script's answer stays the one from before.
[['publish', 'should_publish'], ['pull-request', 'is_enabled']].forEach(([job, output]) => {
  test(`the ${job} job needs ${output} from the script and the variable`, () => {
    const jobText = _readJob(job);
    const condition = jobText.slice(0, jobText.indexOf('runs-on:'));
    assert.ok(_readJob('decide').includes(`${output}: \${{ steps.decision.outputs.${output} }}`));
    assert.ok(condition.includes(`needs.decide.outputs.${output} == 'true'`), condition);
    assert.ok(condition.includes("vars.RELEASES_ENABLED == 'true'"), condition);
    assert.ok(!condition.includes('||'), condition);
  });
});

test('deciding and publishing use the commit CI ran on, after a push that passed', () => {
  ['decide', 'publish'].forEach((job) => {
    assert.match(_readJob(job), /\n          ref: \$\{\{ github\.event\.workflow_run\.head_sha \}\}\n/);
  });
  const decideJob = _readJob('decide');
  const condition = decideJob.slice(0, decideJob.indexOf('runs-on:'));
  assert.ok(condition.includes("github.event.workflow_run.event == 'push'"), condition);
  assert.ok(condition.includes("github.event.workflow_run.conclusion == 'success'"), condition);
});

test('the publish job ends with the check that the release is there', () => {
  const lastStep = _readJob('publish').split('\n      - name: ').at(-1);
  assert.match(lastStep, /\n        run: \.\/scripts\/ci\/check-released\.sh\n/);
  assert.doesNotMatch(lastStep, /\n        (if|continue-on-error):/);
});

test('a later release that was squashed is published', (testContext) => {
  _git('tag', 'v0.1.0', 'main~1');
  testContext.after(() => _git('tag', '-d', 'v0.1.0'));
  _git('checkout', '-q', '-b', 'squashed', 'main~1');
  testContext.after(() => _git('checkout', '-q', '--force', 'main'));
  _commitFile('landed-before');
  _git('merge', '-q', '--squash', 'release-plz-1');
  _git('commit', '-q', '-m', 'release');
  const commit = _git('rev-parse', 'HEAD');
  const pull = { ..._createReleasePull(), merge_commit_sha: commit };
  const { decision, output } = _decide({ commit, pulls: [pull] });
  assert.deepEqual(decision, { shouldPublish: true, reason: 'release pull request #7 was merged' });
  assert.equal(output, 'should_publish=true\nis_enabled=true\n');
});

test('a merge that added other changes is not published', (testContext) => {
  _git('checkout', '-q', '-b', 'moved', 'main~1');
  testContext.after(() => _git('checkout', '-q', '--force', 'main'));
  _commitFile('other');
  _git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  const commit = _git('rev-parse', 'HEAD');
  const pull = { ..._createReleasePull(), merge_commit_sha: commit };
  const { decision, output } = _decide({ commit, pulls: [pull] });
  assert.match(decision.reason, /different files/);
  assert.equal(output, 'should_publish=false\nis_enabled=true\n');
});

test('a version with a tag is not published again', (testContext) => {
  _git('tag', 'v0.2.0', releaseBranchCommit);
  testContext.after(() => _git('tag', '-d', 'v0.2.0'));
  const { decision } = _decide({ pulls: [_createReleasePull()] });
  assert.match(decision.reason, /has a tag already/);
});

[
  ['the version is unknown', { metadata: JSON.stringify({ packages: [OTHER_CRATE] }) }],
  ['cargo prints nothing', { metadata: '' }],
  ['GitHub answers with an error', { pulls: { message: 'Not Found' } }],
  ['the commit is unknown', { commit: 'd'.repeat(40), pulls: [] }],
  ['the rule prints nothing', { fakeDecision: '' }],
  ['the rule prints no decision', { fakeDecision: '{"reason":"unknown"}' }],
].forEach(([name, changes]) => {
  test(`the script fails and publishes nothing when ${name}`, () => {
    const { result, output } = _runScript({ pulls: [_createReleasePull()], ...changes });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, '');
    assert.equal(output, '');
  });
});
