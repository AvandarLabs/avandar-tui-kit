import assert from 'node:assert/strict';
import test from 'node:test';

import { runScenario } from '../../src/scenario_runner.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';

const RUNTIME = Object.freeze({ program: 'sample_lab', programPath: '/bin/sample_lab', tmuxMode: 'full' });

function createRecordingLab(scenarioNames, overridesByScenarioName = {}) {
  const runs = [];
  const events = [];
  const scenarios = Object.fromEntries(scenarioNames.map((name) => [name, createSampleScenario({
    run: async (runtime) => {
      runs.push([name, runtime.configuration.tmux]);
      events.push(`start:${name}`);
      await new Promise((resolve) => setImmediate(resolve));
      events.push(`end:${name}`);
      return { scenario: name };
    },
    ...overridesByScenarioName[name],
  })]));
  return { lab: createSampleLab('sample_lab', { scenarios }), runs, events };
}

test('all runs what applies one after another and reports each result by name', async () => {
  const { lab, runs, events } = createRecordingLab(['zulu', 'skipped', 'alpha'], { skipped: { tmux: ['none'] } });
  const report = await runScenario('all', RUNTIME, lab);
  assert.deepEqual(runs, [['zulu', 'full'], ['alpha', 'full']]);
  assert.deepEqual(events, ['start:zulu', 'end:zulu', 'start:alpha', 'end:alpha']);
  assert.deepEqual([report.layer, report.program, report.tmuxConfig, report.scenario], [4, 'sample_lab', 'full', 'all']);
  assert.deepEqual([report.zulu, report.alpha], [{ scenario: 'zulu' }, { scenario: 'alpha' }]);
  assert.equal('skipped' in report, false);
});

test('all fails instead of passing with nothing to run', async () => {
  const { lab } = createRecordingLab(['alpha'], { alpha: { tmux: ['none'] } });
  await assert.rejects(runScenario('all', RUNTIME, lab), /no scenario of 'sample_lab' applies here/);
});

test('one scenario runs alone, and an unknown scenario or all without a lab is refused', async () => {
  const { lab, runs } = createRecordingLab(['zulu', 'alpha']);
  assert.equal((await runScenario('alpha', RUNTIME, lab)).scenario, 'alpha');
  assert.deepEqual(runs, [['alpha', 'full']]);
  await assert.rejects(runScenario('missing', RUNTIME, lab), /Unsupported scenario 'missing'/);
  await assert.rejects(runScenario('all', RUNTIME, null), /Unsupported scenario 'all'/);
});

test('a report names the scenario asked for when the lab leaves it out', async () => {
  const { lab } = createRecordingLab(['alpha'], { alpha: { run: async () => ({ answered: true }) } });
  const report = await runScenario('alpha', RUNTIME, lab);
  assert.deepEqual([report.scenario, report.answered], ['alpha', true]);
});
