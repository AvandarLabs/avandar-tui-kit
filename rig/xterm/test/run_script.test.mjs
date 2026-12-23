import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const TEST_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const XTERM_ROOT = path.resolve(TEST_DIRECTORY, '..');
const RUN_SCRIPT_PATH = path.join(XTERM_ROOT, 'run.sh');
const HARNESS_SCRIPT_PATH = path.join(XTERM_ROOT, 'src', 'harness.mjs');

function runHarnessCli(cliArgs, options = {}) {
  const isWin = process.platform === 'win32';
  const cliTarget = isWin ? [HARNESS_SCRIPT_PATH, ...cliArgs] : [RUN_SCRIPT_PATH, ...cliArgs];
  return spawnSync(isWin ? process.execPath : 'bash', cliTarget, {
    cwd: options.cwd ?? XTERM_ROOT,
    env: { ...process.env, ...options.envOverrides },
    encoding: 'utf8',
    timeout: options.timeoutMs ?? 60000,
  });
}

function hasMouseEvent(records, mouseKind, column = null, row = null) {
  return records.some(
    (record) =>
      record.mouse_kind === mouseKind &&
      (column === null || record.column === column) &&
      (row === null || record.row === row),
  );
}

function assertInteractiveMouseSteps(interactiveReport) {
  const pointerSteps = interactiveReport.pointerSteps;
  if (process.platform !== 'win32') {
    assert.equal(pointerSteps.hover.filter((record) => record.mouse_kind === 'moved').length, 0);
  }
  assert.ok(hasMouseEvent(pointerSteps.left_click, 'down:left', 10, 5));
  assert.ok(hasMouseEvent(pointerSteps.left_click, 'up:left', 10, 5));
  assert.ok(hasMouseEvent(pointerSteps.left_drag, 'down:left', 12, 6));
  assert.ok(hasMouseEvent(pointerSteps.left_drag, 'drag:left'));
  assert.ok(hasMouseEvent(pointerSteps.left_drag, 'up:left', 18, 6));
  assert.ok(hasMouseEvent(pointerSteps.wheel_down, 'scroll_down', 10, 5));
  assert.ok(hasMouseEvent(pointerSteps.wheel_up, 'scroll_up', 10, 5));
  assert.equal(
    pointerSteps.shift_click.some((record) => record.mouse_kind === 'down:left' && record.shift),
    process.platform === 'darwin',
  );
  assert.ok(pointerSteps.alt_click.some((record) => record.mouse_kind === 'down:left' && record.alt));
  assert.ok(pointerSteps.alt_drag.some((record) => record.mouse_kind === 'drag:left' && record.alt));
}

function assertInteractiveKeyboardPasteAndFocus(interactiveReport) {
  const keySteps = interactiveReport.keyboardSteps;
  assert.ok(keySteps.arrow_up.some((record) => record.code === 'up'));
  assert.ok(keySteps.f1.some((record) => record.code === 'f1'));
  assert.ok(keySteps.ctrl_a.some((record) => record.code === 'char:a' && record.ctrl === true));
  const kittyEnter = interactiveReport.kittyEnterSteps;
  assert.ok(kittyEnter.alt_enter.some((record) => record.code === 'enter' && record.alt === true));
  assert.ok(kittyEnter.shift_enter.some((record) => record.code === 'enter' && !record.shift));
  assert.ok(kittyEnter.ctrl_enter.some((record) => record.code === 'enter' && !record.ctrl));

  if (process.platform !== 'win32') {
    assert.ok(
      interactiveReport.pasteEvents.some(
        (record) =>
          record.event_type === 'paste' &&
          (record.text === 'alpha\rbeta' || record.text === 'alpha\nbeta'),
      ),
    );
    assert.ok(
      interactiveReport.focus.focusLostEvents.some(
        (record) => record.event_type === 'focus' && record.focused === false,
      ),
    );
    assert.ok(
      interactiveReport.focus.focusGainedEvents.some(
        (record) => record.event_type === 'focus' && record.focused === true,
      ),
    );
  }
  assert.equal(interactiveReport.terminalStateAfterExit.mouseTrackingMode, 'none');
  assert.equal(interactiveReport.terminalStateAfterExit.bracketedPasteMode, false);
  assert.equal(interactiveReport.terminalStateAfterExit.sendFocusMode, process.platform === 'win32');
}

function assertBatchSectionRecords(batchReport) {
  assert.equal(batchReport.exitCode, 0);
  assert.equal(batchReport.terminalStateAfterExit.unicodeVersion, '11');
  assert.equal(batchReport.terminalStateAfterExit.mouseTrackingMode, 'none');
  const identityRecord = batchReport.records.find((record) => record.section === 'identity');
  const mouseModesRecord = batchReport.records.find((record) => record.section === 'mouse_modes');
  const colorRecord = batchReport.records.find((record) => record.section === 'background_color');
  assert.equal(identityRecord?.is_tty_available, true);
  assert.equal(identityRecord?.timed_out, false);
  assert.equal(identityRecord?.is_tmux, false);
  assert.ok(mouseModesRecord, 'expected mouse_modes section record');
  assert.ok(colorRecord, 'expected background_color section record');
  if (process.platform !== 'win32') {
    assert.equal(mouseModesRecord.is_m1_expected, true);
    assert.equal(mouseModesRecord.is_m5_reset, true);
    assert.equal(colorRecord.answered, true);
    assert.equal(colorRecord.is_dark, true);
  }
}

test('run.sh --help prints structured plain help to stdout and exits 0 outside repository', () => {
  const helpResult = runHarnessCli(['--help'], {
    cwd: os.tmpdir(),
    envOverrides: { NO_COLOR: '1' },
  });
  assert.equal(helpResult.status, 0);
  assert.equal(helpResult.stderr, '');
  assert.ok(!helpResult.stdout.includes('\x1b['));
  for (const requiredHeading of [
    'Usage:', 'Purpose:', 'Arguments:', 'Scenarios:', 'Options:', 'Streams:', 'Examples:',
  ]) {
    assert.ok(helpResult.stdout.includes(requiredHeading), `missing ${requiredHeading}`);
  }
});

test('run.sh rejects invalid CLI arguments with exit code 2, empty stdout, and recovery hints', () => {
  const invalidInvocations = [
    [],
    ['--unknown-option'],
    ['capability_probe', 'not_a_scenario'],
    ['capability_probe', '--timeout-ms', '0'],
    ['capability_probe', 'batch', '--', '--log', '/tmp/manual.jsonl'],
  ];
  for (const cliArgs of invalidInvocations) {
    const failedResult = runHarnessCli(cliArgs, { envOverrides: { NO_COLOR: '1' } });
    assert.equal(failedResult.status, 2, `expected exit 2 for ${JSON.stringify(cliArgs)}`);
    assert.equal(failedResult.stdout, '');
    assert.match(failedResult.stderr, /Usage:/);
    assert.match(failedResult.stderr, /\u274c/);
    assert.match(failedResult.stderr, /\n {2}\u26a0\ufe0f /);
  }
});

test('run.sh preserves plain Cargo diagnostics when a generic example build fails despite forced color', () => {
  const failedResult = runHarnessCli(['rig_missing_color_example'], {
    envOverrides: { NO_COLOR: '1', CARGO_TERM_COLOR: 'always', RIG_XTERM_PROGRAM_BIN: '' },
  });
  assert.equal(failedResult.status, 1, failedResult.stderr);
  assert.equal(failedResult.stdout, '');
  assert.match(failedResult.stderr, /Building workspace example 'rig_missing_color_example'/);
  assert.match(failedResult.stderr, /error: no example target named `rig_missing_color_example`/);
  assert.match(failedResult.stderr, /Cargo failed to build example/);
  assert.match(failedResult.stderr, /\n {2}\u26a0\ufe0f /);
  assert.doesNotMatch(failedResult.stderr, /\x1b\[/);
});

test('run.sh executes capability_probe all scenario with clean JSON stdout and verified teardown', () => {
  const probeResult = runHarnessCli(['capability_probe', '--', '--push-kitty'], {
    timeoutMs: 60000,
    envOverrides: { NO_COLOR: '1', CARGO_TERM_COLOR: 'always', RIG_XTERM_PROGRAM_BIN: '' },
  });
  assert.equal(probeResult.status, 0, `stderr:\n${probeResult.stderr}`);
  assert.match(probeResult.stderr, /==>/);
  assert.match(probeResult.stderr, /\u2705/);
  assert.doesNotMatch(probeResult.stderr, /\x1b\[/);

  const stdoutLines = probeResult.stdout.trim().split('\n');
  assert.equal(stdoutLines.length, 1);
  const report = JSON.parse(stdoutLines[0]);
  assert.equal(report.layer, 3);
  assert.equal(report.program, 'capability_probe');
  assert.equal(report.scenario, 'all');

  assertBatchSectionRecords(report.batch);
  assert.ok(
    report.osc52.probes[0].osc52Payloads.some(
      (payload) => payload.decodedText === 'tuikit-xterm-osc52-plain',
    ),
  );
  assertInteractiveMouseSteps(report.interactive);
  assertInteractiveKeyboardPasteAndFocus(report.interactive);

  assert.notEqual(report.panic.exitCode, 0);
  assert.notEqual(report.panic.terminalStateBeforePanic.mouseTrackingMode, 'none');
  assert.equal(report.panic.terminalStateAfterPanic.mouseTrackingMode, 'none');
  assert.equal(report.panic.terminalStateAfterPanic.bracketedPasteMode, false);
  assert.equal(report.panic.terminalStateAfterPanic.sendFocusMode, process.platform === 'win32');
});
