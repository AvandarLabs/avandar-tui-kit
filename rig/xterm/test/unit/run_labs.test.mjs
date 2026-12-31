import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { CliUsageError } from '../../src/args.mjs';
import { parseRunLabsArgs, runLabs, runLabsCli, selectCiLabs } from '../../src/run_labs.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

const MACOS_ALONE = Object.freeze({ platform: 'macos', tmux: 'none' });

function writeReport({ reportPath }) {
  fs.writeFileSync(reportPath, '{"scenario":"all"}\n', 'utf8');
}

test('parseRunLabsArgs needs a log directory and a known tmux configuration', () => {
  assert.deepEqual(parseRunLabsArgs(['--tmux', 'full', '--log-dir', '/logs']),
    { tmuxMode: 'full', logDirectory: path.resolve('/logs') });
  assert.equal(parseRunLabsArgs(['--log-dir', '/logs']).tmuxMode, null);
  for (const argv of [[], ['--tmux', 'full'], ['--log-dir'], ['--log-dir', '--tmux'], ['mouse'],
    ['--tmux', 'tiny', '--log-dir', '/logs'], ['--log-dir', '/a', '--log-dir', '/b']]) {
    assert.throws(() => parseRunLabsArgs(argv), CliUsageError, JSON.stringify(argv));
  }
});

test('selectCiLabs keeps the labs that ask for this configuration and can run in it', () => {
  const labs = [
    createSampleLab('everywhere'),
    createSampleLab('tmux_only', { ci: { scenario: 'all', tmux: ['full'] } }),
    createSampleLab('linux_only', { scenarios: { first: createSampleScenario({ platforms: ['linux'] }) } }),
  ];
  assert.deepEqual(selectCiLabs(labs, MACOS_ALONE).map((lab) => lab.name), ['everywhere']);
});

test('runLabs keeps every report, runs the rest after a failure, and names each problem', async () => {
  await withTempDirectory('tuikit-run-labs-', async (logDirectory) => {
    const outcomes = { broken: 1, crashed: new Error('spawn failed'), passing: 0 };
    const results = await runLabs({
      labs: Object.keys(outcomes).map((name) => createSampleLab(name)),
      tmuxMode: null, logDirectory, configuration: MACOS_ALONE,
      runProcess: async (options) => {
        writeReport(options);
        const outcome = outcomes[options.lab.name];
        if (outcome instanceof Error) throw outcome;
        return outcome;
      },
    });
    assert.deepEqual(results, [
      { name: 'broken', problems: ['exited with status 1'] },
      { name: 'crashed', problems: ['spawn failed'] },
      { name: 'passing', problems: [] },
    ]);
    assert.ok(fs.existsSync(path.join(logDirectory, 'passing', 'report.json')));
  });
});

test('runLabs compares a report with the baseline its lab names', async () => {
  await withTempDirectory('tuikit-run-baseline-', async (logDirectory) => {
    const baseline = JSON.parse(fs.readFileSync(new URL('../../../expected/xterm-macos.json', import.meta.url), 'utf8'));
    const runWith = (report) => runLabs({
      labs: [createSampleLab('probe', { baselineFor: () => 'rig/expected/xterm-macos.json' })],
      tmuxMode: null, logDirectory, configuration: MACOS_ALONE,
      runProcess: async ({ reportPath }) => {
        fs.writeFileSync(reportPath, JSON.stringify(report), 'utf8');
        return 0;
      },
    });
    assert.deepEqual(await runWith(baseline), [{ name: 'probe', problems: [] }]);
    const changed = { ...baseline, cell_size: { answered: !baseline.cell_size.answered } };
    const [{ problems }] = await runWith(changed);
    assert.equal(problems.length, 1);
    assert.match(problems[0], /^differs from rig\/expected\/xterm-macos\.json: cell_size\.answered/);
  });
});

test('runLabsCli fails when any lab failed or none applied, and passes otherwise', async () => {
  await withTempDirectory('tuikit-run-cli-', async (logDirectory) => {
    const runCli = async (labs, exitStatus) => {
      let stderrText = '';
      const status = await runLabsCli({
        argv: ['--log-dir', logDirectory], labs,
        stdout: { write: () => assert.fail('stdout must stay empty') },
        stderr: { write: (text) => { stderrText += text; } },
        runProcess: async (options) => { writeReport(options); return exitStatus; },
      });
      return { status, stderrText };
    };
    assert.equal((await runCli([createSampleLab('sample_lab')], 0)).status, 0);
    const failed = await runCli([createSampleLab('sample_lab')], 1);
    assert.equal(failed.status, 1);
    assert.match(failed.stderrText, /\u274c sample_lab\n {2}exited with status 1/);
    const empty = await runCli([], 0);
    assert.equal(empty.status, 1);
    assert.match(empty.stderrText, /No lab applies/);
  });
});
