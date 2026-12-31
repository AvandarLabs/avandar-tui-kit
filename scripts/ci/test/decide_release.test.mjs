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

function git(...args) {
  const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
  return execFileSync('git', [...identity, ...args], {
    cwd: repository,
    encoding: 'utf8',
    env: { ...process.env, ...GIT_ENVIRONMENT },
  }).trim();
}

function commitFile(name) {
  writeFileSync(path.join(repository, name), name);
  git('add', '.');
  git('commit', '-q', '-m', name);
  return git('rev-parse', 'HEAD');
}

before(() => {
  scratch = mkdtempSync(path.join(tmpdir(), 'tuikit-release-'));
  repository = path.join(scratch, 'repository');
  mkdirSync(repository);
  mkdirSync(path.join(scratch, 'bin'));
  mkdirSync(path.join(scratch, 'fake-rule'));
  for (const [name, body] of [
    ['bin/gh', FAKE_GH],
    ['bin/cargo', FAKE_CARGO],
    ['fake-rule/node', FAKE_NODE],
  ]) {
    const file = path.join(scratch, name);
    writeFileSync(file, body);
    chmodSync(file, 0o755);
  }
  git('init', '-q', '-b', 'main');
  commitFile('first');
  git('checkout', '-q', '-b', 'release-plz-1');
  releaseBranchCommit = commitFile('version');
  git('checkout', '-q', 'main');
  git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  mergeCommit = git('rev-parse', 'HEAD');
});

after(() => rmSync(scratch, { recursive: true, force: true }));

/** Runs the script. `fakeDecision` replaces what the rule prints. */
function runScript({
  commit = mergeCommit,
  pulls,
  enabled = 'true',
  metadata = JSON.stringify(METADATA),
  fakeDecision,
  environment = {},
}) {
  const directories = fakeDecision === undefined ? ['bin'] : ['fake-rule', 'bin'];
  const pullsFile = path.join(scratch, 'pulls.json');
  const metadataFile = path.join(scratch, 'metadata.json');
  const outputFile = path.join(scratch, 'output');
  writeFileSync(pullsFile, JSON.stringify(pulls));
  writeFileSync(metadataFile, metadata);
  writeFileSync(outputFile, '');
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

function decide(changes) {
  const { result, output } = runScript(changes);
  assert.equal(result.status, 0, result.stderr);
  return { decision: JSON.parse(result.stdout), output };
}

function createReleasePull() {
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
  const { decision, output } = decide({ pulls: [createReleasePull()] });
  assert.deepEqual(decision, { shouldPublish: true, reason: 'release pull request #7 was merged' });
  assert.equal(output, 'should_publish=true\nis_enabled=true\n');
});

test('an ordinary push is not', () => {
  const { decision, output } = decide({ pulls: [] });
  assert.match(decision.reason, /no release pull request/);
  assert.equal(output, 'should_publish=false\nis_enabled=true\n');
});

for (const enabled of ['', 'false', 'TRUE', 'True', ' true']) {
  test(`releases are off when the variable is '${enabled}'`, () => {
    const { output } = decide({ pulls: [createReleasePull()], enabled });
    assert.equal(output, 'should_publish=false\nis_enabled=false\n');
  });
}

for (const [environment, reason] of [
  [{ CI_EVENT: 'pull_request' }, /push to main/],
  [{ CI_BRANCH: 'other' }, /push to main/],
  [{ CI_CONCLUSION: 'failure' }, /did not succeed/],
]) {
  test(`the script passes ${Object.keys(environment)[0]} on to the rule`, () => {
    const { decision, output } = decide({ pulls: [createReleasePull()], environment });
    assert.match(decision.reason, reason);
    assert.equal(output, 'should_publish=false\nis_enabled=true\n');
  });
}

function readJob(name) {
  const [, rest] = readFileSync(WORKFLOW, 'utf8').split(`\n  ${name}:\n`);
  return rest.split(/\n  \S+:\n/)[0];
}

// A job needs both. The script's answer is exact, while GitHub would take TRUE
// for true. The variable is read again when a failed job is run again, while the
// script's answer stays the one from before.
for (const [job, output] of [['publish', 'should_publish'], ['pull-request', 'is_enabled']]) {
  test(`the ${job} job needs ${output} from the script and the variable`, () => {
    const jobText = readJob(job);
    const condition = jobText.slice(0, jobText.indexOf('runs-on:'));
    assert.ok(readJob('decide').includes(`${output}: \${{ steps.decision.outputs.${output} }}`));
    assert.ok(condition.includes(`needs.decide.outputs.${output} == 'true'`), condition);
    assert.ok(condition.includes("vars.RELEASES_ENABLED == 'true'"), condition);
    assert.ok(!condition.includes('||'), condition);
  });
}

test('deciding and publishing use the commit CI ran on, after a push that passed', () => {
  for (const job of ['decide', 'publish']) {
    assert.match(readJob(job), /\n          ref: \$\{\{ github\.event\.workflow_run\.head_sha \}\}\n/);
  }
  const decideJob = readJob('decide');
  const condition = decideJob.slice(0, decideJob.indexOf('runs-on:'));
  assert.ok(condition.includes("github.event.workflow_run.event == 'push'"), condition);
  assert.ok(condition.includes("github.event.workflow_run.conclusion == 'success'"), condition);
});

test('the publish job ends with the check that the release is there', () => {
  const lastStep = readJob('publish').split('\n      - name: ').at(-1);
  assert.match(lastStep, /\n        run: \.\/scripts\/ci\/check-released\.sh\n/);
  assert.doesNotMatch(lastStep, /\n        (if|continue-on-error):/);
});

test('a later release that was squashed is published', (t) => {
  git('tag', 'v0.1.0', 'main~1');
  t.after(() => git('tag', '-d', 'v0.1.0'));
  git('checkout', '-q', '-b', 'squashed', 'main~1');
  t.after(() => git('checkout', '-q', '--force', 'main'));
  commitFile('landed-before');
  git('merge', '-q', '--squash', 'release-plz-1');
  git('commit', '-q', '-m', 'release');
  const commit = git('rev-parse', 'HEAD');
  const pull = { ...createReleasePull(), merge_commit_sha: commit };
  const { decision, output } = decide({ commit, pulls: [pull] });
  assert.deepEqual(decision, { shouldPublish: true, reason: 'release pull request #7 was merged' });
  assert.equal(output, 'should_publish=true\nis_enabled=true\n');
});

test('a merge that added other changes is not published', (t) => {
  git('checkout', '-q', '-b', 'moved', 'main~1');
  t.after(() => git('checkout', '-q', '--force', 'main'));
  commitFile('other');
  git('merge', '-q', '--no-ff', '-m', 'merge', 'release-plz-1');
  const commit = git('rev-parse', 'HEAD');
  const pull = { ...createReleasePull(), merge_commit_sha: commit };
  const { decision, output } = decide({ commit, pulls: [pull] });
  assert.match(decision.reason, /different files/);
  assert.equal(output, 'should_publish=false\nis_enabled=true\n');
});

test('a version with a tag is not published again', (t) => {
  git('tag', 'v0.2.0', releaseBranchCommit);
  t.after(() => git('tag', '-d', 'v0.2.0'));
  const { decision } = decide({ pulls: [createReleasePull()] });
  assert.match(decision.reason, /has a tag already/);
});

for (const [name, changes] of [
  ['the version is unknown', { metadata: JSON.stringify({ packages: [OTHER_CRATE] }) }],
  ['cargo prints nothing', { metadata: '' }],
  ['GitHub answers with an error', { pulls: { message: 'Not Found' } }],
  ['the commit is unknown', { commit: 'd'.repeat(40), pulls: [] }],
  ['the rule prints nothing', { fakeDecision: '' }],
  ['the rule prints no decision', { fakeDecision: '{"reason":"unknown"}' }],
]) {
  test(`the script fails and publishes nothing when ${name}`, () => {
    const { result, output } = runScript({ pulls: [createReleasePull()], ...changes });
    assert.notEqual(result.status, 0);
    assert.equal(result.stdout, '');
    assert.equal(output, '');
  });
}
