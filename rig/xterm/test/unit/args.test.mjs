import assert from 'node:assert/strict';
import test from 'node:test';

import { CliUsageError, parseHarnessArgs } from '../../src/args.mjs';

test('parseHarnessArgs short-circuits help before double-dash while forwarding help after double-dash', () => {
  assert.equal(parseHarnessArgs(['-h']).isHelp, true);
  assert.equal(parseHarnessArgs(['--help'], { requireTmuxConfig: true }).isHelp, true);
  const forwardedParsed = parseHarnessArgs(['capability_probe', 'batch', '--', '--help']);
  assert.equal(forwardedParsed.isHelp, false);
  assert.deepEqual(forwardedParsed.extraArgs, ['--help']);
});

test('parseHarnessArgs selects all scenario for capability_probe and passthrough for custom programs', () => {
  assert.deepEqual(parseHarnessArgs(['capability_probe']), {
    isHelp: false,
    tmuxConfig: null,
    program: 'capability_probe',
    scenario: 'all',
    timeoutMs: 20000,
    extraArgs: [],
  });
  assert.equal(parseHarnessArgs(['custom_example']).scenario, 'passthrough');
});

test('parseHarnessArgs accepts explicit scenario, timeout-ms, and double-dash program flags', () => {
  const explicitOptions = parseHarnessArgs([
    'capability_probe',
    'interactive',
    '--timeout-ms',
    '15000',
    '--',
    '--push-kitty',
  ]);
  assert.equal(explicitOptions.scenario, 'interactive');
  assert.equal(explicitOptions.timeoutMs, 15000);
  assert.deepEqual(explicitOptions.extraArgs, ['--push-kitty']);
});

test('parseHarnessArgs extracts required stock or full tmux profile when requireTmuxConfig is true', () => {
  const stockParsed = parseHarnessArgs(['stock', 'capability_probe'], { requireTmuxConfig: true });
  assert.equal(stockParsed.tmuxConfig, 'stock');
  assert.equal(stockParsed.program, 'capability_probe');
  assert.equal(stockParsed.scenario, 'all');

  const fullParsed = parseHarnessArgs(
    ['full', 'capability_probe', 'osc52', '--timeout-ms=12000', '--', '--osc52-form', 'tmux'],
    { requireTmuxConfig: true },
  );
  assert.equal(fullParsed.tmuxConfig, 'full');
  assert.equal(fullParsed.scenario, 'osc52');
  assert.equal(fullParsed.timeoutMs, 12000);
  assert.deepEqual(fullParsed.extraArgs, ['--osc52-form', 'tmux']);
});

test('parseHarnessArgs throws CliUsageError with recoveryHint on invalid options or positionals', () => {
  const invalidCases = [
    { argv: [], options: {} },
    { argv: ['capability_probe', 'invalid_scenario'], options: {} },
    { argv: ['capability_probe', '--timeout-ms', '0'], options: {} },
    { argv: ['capability_probe', '--timeout-ms', '-10'], options: {} },
    { argv: ['capability_probe', '--timeout-ms', 'abc'], options: {} },
    { argv: ['capability_probe', '--timeout-ms'], options: {} },
    { argv: ['capability_probe', '--unknown-flag'], options: {} },
    { argv: ['capability_probe', 'batch', 'extra_positional'], options: {} },
    { argv: ['custom', 'capability_probe'], options: { requireTmuxConfig: true } },
    { argv: ['stock'], options: { requireTmuxConfig: true } },
  ];
  for (const invalidCase of invalidCases) {
    assert.throws(
      () => parseHarnessArgs(invalidCase.argv, invalidCase.options),
      (thrownError) =>
        thrownError instanceof CliUsageError &&
        typeof thrownError.recoveryHint === 'string' &&
        thrownError.recoveryHint.length > 0,
    );
  }
});
