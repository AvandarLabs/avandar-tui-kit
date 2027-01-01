import assert from 'node:assert/strict';
import test from 'node:test';

import { runDescribeLabCli } from '../../src/describe_lab.mjs';
import { createSampleLab } from '../fixtures/sample_lab.mjs';

async function runCli(argv) {
  const output = { stdout: '', stderr: '' };
  const createCollectingStream = (streamName) => ({ write: (text) => { output[streamName] += text; } });
  const labs = [createSampleLab('sample_lab', { features: ['one', 'two'], defaultScenario: 'first' })];
  const status = await runDescribeLabCli({ argv, labs, stdout: createCollectingStream('stdout'), stderr: createCollectingStream('stderr') });
  return { status, ...output };
}

test('describe_lab prints how to build a lab, and any other program, as one JSON object', async () => {
  const known = await runCli(['sample_lab']);
  assert.equal(known.status, 0);
  assert.deepEqual(JSON.parse(known.stdout),
    { package: 'sample-package', features: ['one', 'two'], defaultScenario: 'first' });
  const unknown = await runCli(['other_example']);
  assert.deepEqual(JSON.parse(unknown.stdout), { package: null, features: [], defaultScenario: 'passthrough' });
});

test('describe_lab prints the Cargo arguments of the build one per line', async () => {
  const known = (await runCli(['sample_lab', '--cargo-args'])).stdout.trimEnd().split('\n');
  assert.deepEqual(known.slice(0, 2), ['build', '--manifest-path']);
  assert.ok(known[2].endsWith('Cargo.toml'));
  assert.deepEqual(known.slice(3), ['-p', 'sample-package', '--example', 'sample_lab', '--features', 'one,two']);
  const unknown = (await runCli(['other_example', '--cargo-args'])).stdout.trimEnd().split('\n');
  assert.deepEqual(unknown.slice(3), ['--workspace', '--example', 'other_example']);
});

test('describe_lab refuses anything but one plain program name', async () => {
  for (const argv of [[], ['one', 'two'], ['--unknown'], [''], ['two words'], ['../lab'], ['lab.mjs']]) {
    const refused = await runCli(argv);
    assert.equal(refused.status, 2);
    assert.equal(refused.stdout, '');
    assert.match(refused.stderr, /\u274c .*\n {2}\u26a0\ufe0f /);
  }
});

test('describe_lab --help prints the usage on stdout and exits 0', async () => {
  const help = await runCli(['--help']);
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage:/);
  assert.equal(help.stderr, '');
});
