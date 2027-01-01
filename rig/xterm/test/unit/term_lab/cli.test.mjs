import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { runTermLabCli } from '../../../src/labs/term_lab/cli.mjs';
import { listRuns, STEPS_AFTER_EXIT } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION, MEASURED } from '../../fixtures/term_lab_evidence.mjs';

function runCli(argv) {
  const output = { stdout: '', stderr: '' };
  const collect = (name) => ({ write: (text) => { output[name] += text; } });
  return { status: runTermLabCli(argv, { stdout: collect('stdout'), stderr: collect('stderr') }), ...output };
}

test('runs prints what another driver has to do', () => {
  for (const scenarioName of ['app-step', 'background']) {
    const configuration = JSON.stringify({ ...DIRECT_CONFIGURATION, measured: MEASURED });
    const { status, stdout } = runCli(['runs', scenarioName, configuration]);
    assert.equal(status, 0);
    assert.deepEqual(JSON.parse(stdout), {
      runs: listRuns(scenarioName, DIRECT_CONFIGURATION, MEASURED), stepsAfterExit: STEPS_AFTER_EXIT,
    });
  }
});

test('check accepts evidence that holds and says what does not', (context) => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'term-lab-cli-'));
  context.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const evidencePath = path.join(directory, 'evidence.json');
  const [run] = listRuns('exit-clean', DIRECT_CONFIGURATION);
  const evidence = createEvidence(run);
  fs.writeFileSync(evidencePath, JSON.stringify({ run, ...evidence }));
  assert.deepEqual(runCli(['check', 'exit-clean', evidencePath]), { status: 0, stdout: '', stderr: '' });
  fs.writeFileSync(evidencePath, JSON.stringify({ run, ...evidence, exitCode: 3 }));
  const refused = runCli(['check', 'exit-clean', evidencePath]);
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /^exit-clean: exit code/);
});

test('missing and unknown arguments are refused with the usage', () => {
  [[], ['runs', 'exit-clean'], ['runs', 'unknown', '{}'], ['other', 'exit-clean', '{}']].forEach((argv) => {
    const refused = runCli(argv);
    assert.equal(refused.status, 2);
    assert.match(refused.stderr, /Usage:/);
  });
  assert.match(runCli(['--help']).stdout, /^Usage:/);
});
