/** A look is tied to what it is there to see: the wait and the checks together. */

import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { collectEvidence } from '../../../src/labs/term_lab/evidence.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import { createEvidence, DIRECT_CONFIGURATION } from '../../fixtures/term_lab_evidence.mjs';

const createFrame = (number, key, isRepaint = false) => ({
  kind: 'frame', number, is_repaint: isRepaint, rows: [`00 term_lab frame ${number}`, `01  last event: ${key} é界`],
});
const START = createFrame(1, 'none');

/**
 * Drives a run over a lab that logs `frames` up to readiness and `answers` for
 * each key. `screen` says which rows are seen at the look number it is given.
 */
async function drive(scenarioName, { configuration = DIRECT_CONFIGURATION, frames = [START], answers = {},
  screen, paste = () => undefined, records: extra = [], alter = () => {} }) {
  const [run] = listRuns(scenarioName, configuration);
  const evidence = createEvidence(run, extra);
  evidence.configuration = configuration;
  // A result that went to a file is not on the screen.
  if (run.finalText === null) evidence.looks.after.rows = [''];
  alter(evidence);
  const readyIndex = evidence.records.findIndex((record) => record.kind === 'ready');
  const endIndex = evidence.records.findIndex((record) => record.kind === 'child_exit');
  const end = evidence.records.slice(endIndex, -1);
  const lineAfterExit = evidence.records.at(-1);
  const records = [...evidence.records.slice(0, readyIndex).filter((record) => record.kind !== 'frame'),
    ...frames, ...evidence.records.slice(readyIndex, endIndex)];
  let numLooks = 0;
  let isEnded = false;
  const session = {
    timeoutMs: 200,
    readRecords: () => records,
    waitForReady: async () => {},
    waitForRecords: async (selectValue, description) => {
      const found = selectValue(records);
      assert.ok(found, `nothing for ${description}`);
      return found;
    },
    async act({ value }) {
      records.push(...(answers[value] ?? []));
      if (value === 'q') { records.push(...end); isEnded = true; }
      if (value === 'Enter') records.push(lineAfterExit);
    },
    async look() {
      if (isEnded) return evidence.looks.after;
      numLooks += 1;
      return { ...evidence.looks.entered, rows: screen(records, numLooks), ...paste(records, numLooks) };
    },
    waitForExit: async () => run.exitCode,
  };
  const collected = await collectEvidence(session, run);
  const finished = { ...evidence, ...collected };
  checkRun(scenarioName, run, finished);
  return { run, evidence: finished };
}

/** The newest frame up to `number`: where a screen that stops updating stays. */
const rowsOf = (number) => (records) => records.findLast((record) => record.kind === 'frame' && record.number <= number).rows;
const lastRows = (records) => records.findLast((record) => record.kind === 'frame').rows;

const PRESS = (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press' } });
const REDIRECTED = { kind: 'redirected_stdout', text: `${TEXTS.result}\n` };
const typedAnswers = { x: [PRESS("Char('x')"), createFrame(2, "Char('x')"), createFrame(3, "Char('x')")] };
const redirected = (options) => drive('redirected', { answers: typedAnswers, records: [REDIRECTED], ...options });

const NOT_SEEN = (name) => new RegExp(`the look '${name}' never saw what it waited for, with the rows`);

test('a screen that stays at frame 1 after x fails', async () => {
  await assert.rejects(redirected({ screen: rowsOf(1) }), NOT_SEEN('typed'));
});

test('a later frame of the key, from a release, may be on the screen', async () => {
  await redirected({ screen: lastRows });
});

test('a resize at startup may redraw before the first look', async () => {
  await redirected({ frames: [START, createFrame(2, 'not a key', true)], screen: lastRows,
    answers: { x: [PRESS("Char('x')"), createFrame(3, "Char('x')")] } });
});

test('a screen that stays at frame 1 after s fails', async () => {
  await assert.rejects(drive('child-program', {
    answers: { s: [createFrame(2, "Char('s')", true)] }, screen: rowsOf(1),
  }), NOT_SEEN('resumed'));
});

const PANIC_RECORDS = [
  { kind: 'output', writer: 'frame', text: 'half \x1b[' },
  { kind: 'hook', thread: 'worker', message: TEXTS.backgroundPanic, is_guard_active: true },
  { kind: 'background_panic', thread: 'worker', message: TEXTS.backgroundPanic, location: 'interface.rs:1:1' },
];
const INTERRUPTED = createFrame(2, "Char('t')");
const REPAINT = createFrame(3, "Char('t')", true);
const panicked = (screen, answers = [INTERRUPTED, REPAINT]) => drive('panic-background', {
  answers: { t: answers, x: [PRESS("Char('x')")] }, records: PANIC_RECORDS, screen,
  alter: (evidence) => {
    const entered = evidence.records.find((record) => record.phase === 'entered' && record.kind === 'terminal_state');
    evidence.records.unshift({ ...entered, phase: 'after-background-panic' });
  },
});

test('a screen that shows the repaint of the panic passes', async () => {
  await panicked(lastRows);
});

test('a screen that stays at frame 1 after t fails', async () => {
  await assert.rejects(panicked(rowsOf(1)), NOT_SEEN('repainted'));
});

test('a screen that stays at the interrupted frame fails', async () => {
  await assert.rejects(panicked(rowsOf(2)), NOT_SEEN('repainted'));
});

const RESIZE = createFrame(2, 'not a key', true);

test('a resize after t does not end the wait for the repaint of the panic', async () => {
  const later = [createFrame(3, "Char('t')"), createFrame(4, "Char('t')", true)];
  await panicked((records, numLooks) => {
    if (numLooks === 3) records.push(...later);
    return lastRows(records);
  }, [RESIZE]);
  await assert.rejects(panicked(lastRows, [RESIZE]), NOT_SEEN('repainted'));
});

const configurationOf = (terminal, tmux) => ({ terminal, platform: 'macos', tmux });

for (const [terminal, tmux] of [['xterm', 'none'], ['orca', 'none'], ['iterm2', 'stock']]) {
  test(`rows that cannot be read fail in ${terminal} with tmux '${tmux}'`, async () => {
    await assert.rejects(redirected({
      configuration: configurationOf(terminal, tmux), screen: () => null,
    }), /the rows of '\w+' cannot be read/);
  });
}

test('rows that cannot be read pass in iTerm2 without tmux', async () => {
  await redirected({ configuration: configurationOf('iterm2', 'none'), screen: () => null });
});

const PANE = {
  alternate_on: true, cursor_flag: false, mouse_button_flag: true, mouse_sgr_flag: true,
};
const switched = (phase, isOn) => [
  { kind: 'guard', phase: 'paste-switched', active_steps: isOn ? ['paste'] : [], skipped_steps: [] },
  { kind: 'terminal_state', phase, modes: {} },
];

/** `outer` says whether the outer terminal brackets pastes, given whether the guard does. */
function switchPastes(tmuxVersion, outer, { screen = lastRows, hasRelease = false } = {}) {
  let numSwitches = 0;
  const isOn = () => numSwitches % 2 === 1;
  const answers = { get p() {
    numSwitches += 1;
    const number = (hasRelease ? 2 * numSwitches : numSwitches + 1);
    const release = hasRelease ? [createFrame(number + 1, "Char('p')")] : [];
    return [...switched('paste-switched', isOn()), createFrame(number, "Char('p')"), ...release];
  } };
  return drive('paste-switch', {
    configuration: configurationOf('xterm', 'stock'), answers, screen,
    paste: () => ({ terminalState: null, paneFlags: PANE, tmuxVersion, isOuterPasteOn: outer(isOn()) }),
    alter: (evidence) => {
      evidence.measured.modes.bracketed_paste.after_enable = null;
      for (const record of evidence.records) if (record.kind === 'terminal_state') record.modes = {};
      evidence.looks.after = { ...evidence.looks.after, terminalState: null,
        paneFlags: { ...PANE, alternate_on: false, cursor_flag: true, mouse_button_flag: false, mouse_sgr_flag: false } };
    },
  });
}

test('under tmux 3.3 the outer paste mode has to follow the guard', async () => {
  await switchPastes('tmux 3.3a', (isOn) => isOn);
  await assert.rejects(switchPastes('tmux 3.3a', () => false), NOT_SEEN('on'));
  await assert.rejects(switchPastes('tmux 3.3a', () => true), NOT_SEEN('entered'));
});

test('tmux 3.8 may keep the outer paste mode on throughout', async () => {
  await switchPastes('tmux 3.8a', () => true);
});

test('a screen that stays at the frame of an earlier paste switch fails at the next one', async () => {
  const followsGuard = (isOn) => isOn;
  await assert.rejects(switchPastes('tmux 3.3a', followsGuard, { screen: rowsOf(2) }), NOT_SEEN('off'));
  await assert.rejects(switchPastes('tmux 3.3a', followsGuard, { screen: rowsOf(3) }), NOT_SEEN('on-again'));
});

test('a later frame of a paste switch, from a release, may be on the screen', async () => {
  await switchPastes('tmux 3.3a', (isOn) => isOn, { hasRelease: true });
});

test('unrelated rows of a paste switch fail when its evidence is checked again', async () => {
  const { run, evidence } = await switchPastes('tmux 3.3a', (isOn) => isOn);
  for (const name of ['on', 'off', 'on-again']) {
    const looks = { ...evidence.looks, [name]: { ...evidence.looks[name], rows: ['Not a logged frame'] } };
    assert.throws(() => checkRun('paste-switch', run, { ...evidence, looks }),
      new RegExp(`a logged frame is whole in '${name}'`));
  }
});

test('a run that never gets ready takes no look at a frame', () => {
  for (const name of ['setup-fails', 'app-step']) {
    for (const run of listRuns(name, DIRECT_CONFIGURATION).filter((each) => !each.isReadyExpected)) {
      assert.deepEqual(run.steps, [], run.name);
    }
  }
});
