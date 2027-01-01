import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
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
  assert.match(labList, /^ {4}batch +Every section that needs no input\./m);
  assert.equal(runCli('list').stdout, labList);
});

test('a scenario is selected by name, by default, and as all for its tmux configuration', async () => {
  const keyboard = await selectScenario('mouse_lab', 'keyboard', 'none');
  assert.equal(await selectScenario('mouse_lab', '', 'none'), keyboard);
  assert.deepEqual((await selectScenario('mouse_lab', 'all', 'none')).tmux, ['none']);
  assert.ok((await selectScenario('capability_probe', '', 'full')).tmux.includes('full'));
});

test('passthrough needs no lab file, and every other scenario does', async () => {
  assert.ok((await selectScenario('custom_example', 'passthrough', 'stock')).tmux.includes('stock'));
  for (const scenario of ['', 'all', 'batch']) {
    const refused = runCli('check', 'custom_example', scenario, 'none');
    assert.equal(refused.status, 2, scenario);
    assert.equal(refused.stdout, '');
    assert.match(refused.stderr, /\u274c .*'custom_example' has no lab file for Orca\.\n {2}\u26a0\ufe0f .*rig\/orca\/labs\/custom_example\.mjs/);
  }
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

test("a help flag among the program's own arguments is the program's", (context) => {
  // A failed run keeps its log directory, so give it one this test removes.
  const env = { ...process.env, TMPDIR: createLabDirectory(context, {}) };
  for (const helpFlag of ['--help', '-h']) {
    const run = spawnSync(process.execPath, [SCRIPT_PATH, 'run', 'custom_example', 'passthrough', 'none', '1000',
      '/no/orca', '', '/no/binary', helpFlag], { encoding: 'utf8', env });
    assert.equal(run.status, 1, helpFlag);
    assert.equal(run.stdout, '');
    assert.match(run.stderr, /\/no\/orca/);
  }
});

test('a path through a symlink does the same work as the real path', (context) => {
  const directory = createLabDirectory(context, {});
  const linked = path.join(directory, 'linked-rig');
  symlinkSync(RIG_DIRECTORY, linked, 'junction');
  const env = { ...process.env, TMPDIR: directory };
  for (const script of [SCRIPT_PATH, path.join(linked, 'orca', 'run_lab.mjs')]) {
    const runScript = (...cliArgs) => spawnSync(process.execPath, [script, ...cliArgs], { encoding: 'utf8', env });
    assert.match(runScript('list').stdout, /mouse_lab: /, script);
    assert.equal(runScript('check', 'custom_example', '', 'none').status, 2, script);
    const failed = runScript('run', 'custom_example', 'passthrough', 'none', '1000', '/no/orca', '', '/no/binary');
    assert.equal(failed.status, 1, script);
    assert.match(failed.stderr, /\/no\/orca/);
  }
});

test('the help list names the options each program takes', async () => {
  const labList = await formatLabList();
  const [probeList, mouseList] = labList.split(/^(?=  mouse_lab:)/m);
  for (const [programList, options] of [
    [probeList, ['--osc52 <token>', '--osc52-form <auto|plain|tmux|both>', '--push-kitty',
      '--osc52 tuikit-orca-osc52-probe']],
    [mouseList, ['--query-modes', '--settings <json>']],
  ]) {
    for (const option of options) {
      assert.ok(programList.includes(option), `missing ${option} in:\n${programList}`);
    }
  }
});

test('labs are listed and described with no package of the xterm.js harness installed', (context) => {
  // A copy outside the repository, so no node_modules directory can be found
  // from it.
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'tuikit-no-packages-')));
  context.after(() => rmSync(root, { recursive: true, force: true }));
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

function createLabDirectory(context, files) {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'tuikit-orca-labs-')));
  context.after(() => rmSync(directory, { recursive: true, force: true }));
  for (const [name, source] of Object.entries(files)) writeFileSync(path.join(directory, name), source);
  return directory;
}

test('all runs what applies in file order, and keys each result by its scenario', async (context) => {
  const directory = createLabDirectory(context, { 'ordered.mjs': `
    const scenario = (name, isInAll, tmux) => ({ summary: name, isInAll, tmux, run: async (runtime) => {
      runtime.calls.push(name);
      return [{ name }];
    } });
    export default { summary: 'Order', defaultScenario: 'second', scenarios: {
      second: scenario('second', true, ['none']),
      first: scenario('first', true, ['none']),
      alone: scenario('alone', false, ['none']),
      piped: scenario('piped', true, ['full']),
    } };
  ` });
  const calls = [];
  const all = await selectScenario('ordered', 'all', 'none', directory);
  const result = await all.run({ calls });
  assert.deepEqual(calls, ['second', 'first']);
  assert.deepEqual(Object.keys(result), ['scenario', 'second', 'first']);
  assert.deepEqual(result, { scenario: 'all', second: [{ name: 'second' }], first: [{ name: 'first' }] });
});

test('a lab file that cannot be loaded or lacks a field is named', async (context) => {
  const lab = (fields) => `export default { summary: 's', defaultScenario: 'one', scenarios: {
    one: { summary: 's', isInAll: true, tmux: ['none'], run() {} } }, ${fields} };`;
  const broken = {
    syntax: 'export default {',
    empty: '',
    summary: lab('summary: 3'),
    defaultScenario: lab("defaultScenario: 'two'"),
    scenarios: lab('scenarios: null'),
    run: lab("scenarios: { one: { summary: 's', isInAll: true, tmux: ['none'] } }"),
  };
  for (const [name, source] of Object.entries(broken)) {
    const directory = createLabDirectory(context, { [`${name}.mjs`]: source });
    const namesFile = new RegExp(`rig/orca/labs/${name}\\.mjs`);
    await assert.rejects(selectScenario(name, '', 'none', directory), namesFile, name);
    await assert.rejects(formatLabList(directory), namesFile, name);
  }
});

test('a scenario field that is missing or invalid is named with its scenario', async (context) => {
  const entry = (fields) => `{ summary: 's', isInAll: true, tmux: ['stock'], run: async () => [], ${fields} }`;
  const lab = (second) => `export default { summary: 's', defaultScenario: 'one', scenarios: {
    one: ${entry('')}, two: ${second} } };`;
  const directory = createLabDirectory(context, { 'valid.mjs': lab(entry('')) });
  const all = await selectScenario('valid', 'all', 'stock', directory);
  assert.deepEqual(Object.keys(await all.run({})), ['scenario', 'one', 'two']);
  const broken = [['summary', 'summary: 3'], ['isInAll', 'isInAll: 1'], ['tmux', "tmux: ['stcok']"],
    ['tmux', 'tmux: []'], ['tmux', "tmux: 'stock'"], ['run', 'run: null']];
  for (const [index, [field, override]] of broken.entries()) {
    const name = `broken${index}`;
    writeFileSync(path.join(directory, `${name}.mjs`), lab(entry(override)));
    await assert.rejects(selectScenario(name, 'all', 'stock', directory),
      new RegExp(`rig/orca/labs/${name}\\.mjs has a missing or invalid 'scenarios\\.two\\.${field}'`), override);
  }
});

test('a broken lab file leaves help and usage errors of run.sh working', {
  skip: process.platform === 'win32' && 'run.sh needs bash and Unix paths',
}, (context) => {
  const directory = createLabDirectory(context, {});
  for (const copied of ['orca', path.join('xterm', 'src')]) {
    cpSync(path.join(RIG_DIRECTORY, copied), path.join(directory, 'rig', copied), { recursive: true });
  }
  writeFileSync(path.join(directory, 'rig', 'orca', 'labs', 'broken.mjs'), 'export default {');
  const runCopy = (...cliArgs) => spawnSync(path.join(directory, 'rig', 'orca', 'run.sh'), cliArgs, { encoding: 'utf8' });
  const help = runCopy('--help');
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout, /^ {2}broken$/m);
  assert.match(help.stdout, /just orca capability_probe/);
  assert.match(help.stderr, /rig\/orca\/labs\/broken\.mjs/);
  const usage = runCopy();
  assert.equal(usage.status, 2, usage.stderr);
  assert.match(usage.stderr, /Missing required <program> argument/);
});
