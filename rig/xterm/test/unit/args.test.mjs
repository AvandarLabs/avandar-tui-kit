import assert from 'node:assert/strict';
import test from 'node:test';

import { CliUsageError, parseHarnessArgs } from '../../src/args.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';

const LABS = Object.freeze([
  createSampleLab('sample_lab', {
    timeoutMs: 9000,
    scenarios: {
      batch: createSampleScenario(),
      tmuxOnly: createSampleScenario({ isInAll: false, tmux: ['full'] }),
    },
  }),
]);

test('parseHarnessArgs short-circuits help before double-dash while forwarding help after double-dash', () => {
  assert.equal(parseHarnessArgs(['-h'], LABS).isHelp, true);
  assert.equal(parseHarnessArgs(['--help'], LABS, { requireTmuxConfig: true }).isHelp, true);
  const forwardedParsed = parseHarnessArgs(['sample_lab', 'batch', '--', '--help'], LABS);
  assert.equal(forwardedParsed.isHelp, false);
  assert.deepEqual(forwardedParsed.extraArgs, ['--help']);
});

test('parseHarnessArgs takes the default scenario and timeout from the lab, and passthrough elsewhere', () => {
  assert.deepEqual(parseHarnessArgs(['sample_lab'], LABS), {
    isHelp: false,
    tmuxConfig: null,
    program: 'sample_lab',
    scenario: 'all',
    timeoutMs: 9000,
    extraArgs: [],
  });
  const customProgram = parseHarnessArgs(['custom_example'], LABS);
  assert.deepEqual([customProgram.scenario, customProgram.timeoutMs], ['passthrough', 20000]);
  assert.equal(parseHarnessArgs(['sample_lab', 'passthrough'], LABS).scenario, 'passthrough');
});

test('parseHarnessArgs accepts explicit scenario, timeout-ms, and double-dash program flags', () => {
  const explicitOptions = parseHarnessArgs(
    ['sample_lab', 'batch', '--timeout-ms', '15000', '--', '--push-kitty'], LABS,
  );
  assert.equal(explicitOptions.scenario, 'batch');
  assert.equal(explicitOptions.timeoutMs, 15000);
  assert.deepEqual(explicitOptions.extraArgs, ['--push-kitty']);
});

test('parseHarnessArgs extracts required stock or full tmux profile when requireTmuxConfig is true', () => {
  const stockParsed = parseHarnessArgs(['stock', 'sample_lab'], LABS, { requireTmuxConfig: true });
  assert.equal(stockParsed.tmuxConfig, 'stock');
  assert.equal(stockParsed.program, 'sample_lab');
  assert.equal(stockParsed.scenario, 'all');

  const fullParsed = parseHarnessArgs(
    ['full', 'sample_lab', 'tmuxOnly', '--timeout-ms=12000', '--', '--osc52-form', 'tmux'],
    LABS,
    { requireTmuxConfig: true },
  );
  assert.equal(fullParsed.tmuxConfig, 'full');
  assert.equal(fullParsed.scenario, 'tmuxOnly');
  assert.equal(fullParsed.timeoutMs, 12000);
  assert.deepEqual(fullParsed.extraArgs, ['--osc52-form', 'tmux']);
});

test('parseHarnessArgs refuses a scenario where it does not apply, naming the configuration', () => {
  assert.throws(() => parseHarnessArgs(['stock', 'sample_lab', 'tmuxOnly'], LABS, { requireTmuxConfig: true }),
    (error) => error instanceof CliUsageError && error.message.includes("tmux 'stock'"));
  assert.throws(() => parseHarnessArgs(['sample_lab', 'tmuxOnly'], LABS), /does not apply .* tmux 'none'/);
});

test('parseHarnessArgs names what a refused scenario could have been', () => {
  assert.throws(() => parseHarnessArgs(['sample_lab', 'missing'], LABS), (error) => {
    assert.equal(error.recoveryHint, 'Expected one of: all, batch, tmuxOnly, passthrough.');
    return true;
  });
  assert.throws(() => parseHarnessArgs(['custom_example', 'batch'], LABS), (error) => {
    assert.match(error.message, /'custom_example' has no lab file/);
    assert.match(error.recoveryHint, /rig\/xterm\/src\/labs\/custom_example\.mjs/);
    return true;
  });
});

test('parseHarnessArgs throws CliUsageError with recoveryHint on invalid options or positionals', () => {
  const invalidCases = [
    { argv: [], options: {} },
    { argv: ['sample_lab', '--timeout-ms', '0'], options: {} },
    { argv: ['sample_lab', '--timeout-ms', '-10'], options: {} },
    { argv: ['sample_lab', '--timeout-ms', 'abc'], options: {} },
    { argv: ['sample_lab', '--timeout-ms'], options: {} },
    { argv: ['sample_lab', '--unknown-flag'], options: {} },
    { argv: ['sample_lab', 'batch', 'extra_positional'], options: {} },
    { argv: ['custom', 'sample_lab'], options: { requireTmuxConfig: true } },
    { argv: ['stock'], options: { requireTmuxConfig: true } },
  ];
  for (const invalidCase of invalidCases) {
    assert.throws(
      () => parseHarnessArgs(invalidCase.argv, LABS, invalidCase.options),
      (thrownError) =>
        thrownError instanceof CliUsageError &&
        typeof thrownError.recoveryHint === 'string' &&
        thrownError.recoveryHint.length > 0,
    );
  }
});
