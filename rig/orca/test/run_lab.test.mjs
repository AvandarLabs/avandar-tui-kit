import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { formatLabList, selectScenario } from '../run_lab.mjs';

const SCRIPT_PATH = fileURLToPath(new URL('../run_lab.mjs', import.meta.url));

const RIG_DIRECTORY = fileURLToPath(new URL('../../', import.meta.url));

function runCli(...cliArgs) {
  return spawnSync(process.execPath, [SCRIPT_PATH, ...cliArgs], { encoding: 'utf8' });
}

test('every lab file is listed with its default and its scenarios', async () => {
  const labList = await formatLabList();
  assert.match(labList, /^ {2}capability_probe: .*\(default: 'batch'\)$/m);
  assert.match(labList, /^ {2}mouse_lab: .*\(default: 'keyboard'\)$/m);
  assert.match(labList, /^ {4}keyboard +X1 and X13.*\(only tmux none\)$/m);
  assert.equal(runCli('list').stdout, labList);
});

test('a scenario is selected by name, by default, and as all in file order', async () => {
  const keyboard = await selectScenario('mouse_lab', 'keyboard', 'none');
  assert.equal(await selectScenario('mouse_lab', '', 'none'), keyboard);
  assert.deepEqual((await selectScenario('mouse_lab', 'all', 'none')).tmux, ['none']);
  assert.ok((await selectScenario('capability_probe', '', 'full')).tmux.includes('full'));
});

test('passthrough needs no lab file, and every other scenario does', async () => {
  assert.ok((await selectScenario('custom_example', 'passthrough', 'stock')).tmux.includes('stock'));
  const refused = runCli('check', 'custom_example', '', 'none');
  assert.equal(refused.status, 2);
  assert.equal(refused.stdout, '');
  assert.match(refused.stderr, /\u274c .*'custom_example' has no lab file for Orca\.\n {2}\u26a0\ufe0f .*rig\/orca\/labs\/custom_example\.mjs/);
});

test('a scenario that is unknown or does not apply is refused before any work', () => {
  const unknown = runCli('check', 'mouse_lab', 'batch', 'none');
  assert.equal(unknown.status, 2);
  assert.match(unknown.stderr, /Expected one of: all, keyboard, passthrough\./);
  for (const scenario of ['', 'keyboard', 'all']) {
    const misplaced = runCli('check', 'mouse_lab', scenario, 'full');
    assert.equal(misplaced.status, 2, scenario);
    assert.match(misplaced.stderr, /does not apply with tmux 'full'/);
  }
  assert.equal(runCli('check', 'capability_probe', 'batch', 'full').status, 0);
});

test('help wins over other arguments, and missing arguments fail without work', () => {
  const help = runCli('run', '--help');
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage:/);
  assert.equal(help.stderr, '');
  for (const cliArgs of [[], ['run'], ['check', 'mouse_lab', '', 'tiny']]) {
    const refused = runCli(...cliArgs);
    assert.equal(refused.status, 2);
    assert.equal(refused.stdout, '');
    assert.match(refused.stderr, /just orca --help/);
  }
});

test('the help list names the options each program takes', async () => {
  const labList = await formatLabList();
  for (const option of ['--osc52 <token>', '--osc52-form <auto|plain|tmux|both>', '--push-kitty',
    '--query-modes', '--settings <json>', '--osc52 tuikit-orca-osc52-probe']) {
    assert.ok(labList.includes(option), `missing ${option} in:\n${labList}`);
  }
});

test('labs are listed and described with no package of the xterm.js harness installed', (t) => {
  // A copy outside the repository, so no node_modules directory can be found from it.
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'tuikit-no-packages-')));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const directory of ['orca', path.join('xterm', 'src')]) {
    cpSync(path.join(RIG_DIRECTORY, directory), path.join(root, 'rig', directory), { recursive: true });
  }
  const runCopy = (script, ...cliArgs) => {
    const result = spawnSync(process.execPath, [path.join(root, 'rig', script), ...cliArgs], { encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout;
  };
  const describeScript = path.join('xterm', 'src', 'describe_lab.mjs');
  assert.match(runCopy(describeScript, 'mouse_lab', '--cargo-args'), /^build\n/);
  assert.equal(JSON.parse(runCopy(describeScript, 'capability_probe')).package, 'rig-probe');
  assert.equal(JSON.parse(runCopy(describeScript, 'custom_example')).defaultScenario, 'passthrough');
  assert.match(runCopy(path.join('orca', 'run_lab.mjs'), 'list'), /mouse_lab: /);
});
