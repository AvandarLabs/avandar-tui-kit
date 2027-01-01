import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import { CliUsageError } from '../../src/args.mjs';
import { createConfiguration, loadLabs } from '../../src/lab_registry.mjs';
import { parseRunLabsArgs, runLabProcess, runLabs, runLabsCli, selectCiLabs } from '../../src/run_labs.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

const MACOS_ALONE = Object.freeze({ platform: 'macos', tmux: 'none' });

function buildReport({ lab, tmuxMode }, overrides = {}) {
  return JSON.stringify({ program: lab.name, tmuxConfig: tmuxMode, scenario: lab.ci.scenario, ...overrides });
}

function writeReport(options) {
  fs.writeFileSync(options.reportPath, `${buildReport(options)}\n`, 'utf8');
}

test('parseRunLabsArgs needs a log directory and a known tmux configuration', () => {
  assert.deepEqual(parseRunLabsArgs(['--tmux', 'full', '--log-dir', '/logs']),
    { tmuxMode: 'full', logDirectory: path.resolve('/logs') });
  assert.equal(parseRunLabsArgs(['--log-dir', '/logs']).tmuxMode, null);
  for (const argv of [[], ['--tmux', 'full'], ['--log-dir'], ['--log-dir', ''], ['--log-dir', '--tmux'], ['mouse'],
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
    for (const name of Object.keys(outcomes)) {
      assert.ok(fs.existsSync(path.join(logDirectory, name, 'report.json')), name);
    }
  });
});

test('runLabs compares a report with the baseline its lab names', async () => {
  await withTempDirectory('tuikit-run-baseline-', async (logDirectory) => {
    const baseline = JSON.parse(fs.readFileSync(new URL('../../../expected/xterm-macos.json', import.meta.url), 'utf8'));
    const runWith = (report) => runLabs({
      labs: [createSampleLab('probe', { baselineFor: () => 'rig/expected/xterm-macos.json' })],
      tmuxMode: null, logDirectory, configuration: MACOS_ALONE,
      runProcess: async (options) => {
        fs.writeFileSync(options.reportPath, buildReport(options, report), 'utf8');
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

test('runLabs fails a lab that exits 0 without a report of the run it was asked for', async () => {
  const cases = [
    [null, /^wrote no report$/],
    [() => '', /^wrote an empty report$/],
    [() => 'not json', /^wrote a report that is not a JSON object$/],
    [() => 'null', /^wrote a report that is not a JSON object$/],
    [(options) => buildReport(options, { program: 'other' }), /^report has program "other", expected "sample_lab"$/],
    [(options) => buildReport(options, { tmuxConfig: null }), /^report has tmuxConfig null, expected "full"$/],
    [(options) => buildReport(options, { scenario: 'first' }), /^report has scenario "first", expected "all"$/],
  ];
  await withTempDirectory('tuikit-run-report-', async (logDirectory) => {
    const runWith = async (buildText) => {
      const [{ problems }] = await runLabs({
        labs: [createSampleLab('sample_lab')], tmuxMode: 'full', logDirectory,
        configuration: { platform: 'macos', tmux: 'full' },
        runProcess: async (options) => {
          if (buildText !== null) fs.writeFileSync(options.reportPath, buildText(options), 'utf8');
          return 0;
        },
      });
      return problems;
    };
    for (const [buildText, expectedProblem] of cases) {
      assert.deepEqual(await runWith(buildReport), []);
      const problems = await runWith(buildText);
      assert.equal(problems.length, 1, String(expectedProblem));
      assert.match(problems[0], expectedProblem);
    }
  });
});

test('runLabsCli says what it skipped and compared, and ends with one mark per lab it ran', async () => {
  await withTempDirectory('tuikit-run-lines-', async (logDirectory) => {
    let stderrText = '';
    const labs = [
      createSampleLab('compared', { baselineFor: () => 'rig/expected/xterm-macos.json' }),
      createSampleLab('plain'),
      createSampleLab('tmux_only', { ci: { scenario: 'all', tmux: ['full'] } }),
      createSampleLab('nowhere', { scenarios: { first: createSampleScenario({ platforms: [] }) } }),
    ];
    const baseline = JSON.parse(fs.readFileSync(new URL('../../../expected/xterm-macos.json', import.meta.url), 'utf8'));
    await runLabsCli({
      argv: ['--log-dir', logDirectory], labs,
      stderr: { write: (text) => { stderrText += text; } },
      runProcess: async (options) => {
        const report = options.lab.name === 'compared' ? baseline : {};
        fs.writeFileSync(options.reportPath, buildReport(options, report), 'utf8');
        return 0;
      },
    });
    const lines = stderrText.trimEnd().split('\n');
    assert.ok(lines.includes('compared: compared with rig/expected/xterm-macos.json'), stderrText);
    assert.ok(lines.includes('plain: no baseline'), stderrText);
    assert.ok(lines.some((line) => /^==> skipped tmux_only: ci\.tmux does not list 'none'$/.test(line)), stderrText);
    assert.ok(lines.some((line) => /^==> skipped nowhere: scenario 'all' does not apply to \w+ with tmux 'none'$/.test(line)), stderrText);
    assert.deepEqual(lines.slice(-2), ['\u2705 compared', '\u2705 plain']);
  });
});

// RIG_XTERM_PROGRAM_BIN stops each real run at its build step: no Cargo,
// browser or tmux.
test('runLabProcess runs the harness of the tmux mode and logs into the lab directory', async (context) => {
  const lab = (await loadLabs()).find((candidate) =>
    [null, 'full'].every((tmuxMode) => selectCiLabs([candidate], createConfiguration(tmuxMode)).length === 1));
  assert.ok(lab, 'a lab whose ci entry applies alone and in full tmux');
  const previousBinary = process.env.RIG_XTERM_PROGRAM_BIN;
  context.after(() => {
    if (previousBinary === undefined) delete process.env.RIG_XTERM_PROGRAM_BIN;
    else process.env.RIG_XTERM_PROGRAM_BIN = previousBinary;
  });
  await withTempDirectory('tuikit-run-process-', async (logDirectory) => {
    process.env.RIG_XTERM_PROGRAM_BIN = path.join(logDirectory, 'missing');
    for (const tmuxMode of [null, 'full']) {
      const labLogDirectory = path.join(logDirectory, String(tmuxMode));
      fs.mkdirSync(labLogDirectory);
      const reportPath = path.join(labLogDirectory, 'report.json');
      assert.equal(await runLabProcess({ lab, tmuxMode, labLogDirectory, reportPath }), 1);
      assert.equal(fs.readFileSync(reportPath, 'utf8'), '');
      const [logName] = fs.readdirSync(labLogDirectory).filter((name) => name.startsWith('lifecycle-'));
      const [record] = fs.readFileSync(path.join(labLogDirectory, logName), 'utf8').trimEnd().split('\n').map(JSON.parse);
      assert.deepEqual([record.program, record.scenario, record.tmuxMode], [lab.name, lab.ci.scenario, tmuxMode]);
    }
  });
});
