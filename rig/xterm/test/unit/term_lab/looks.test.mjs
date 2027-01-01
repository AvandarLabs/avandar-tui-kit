/**
 * A look is tied to what it is there to see: the wait and the checks together.
 */

import assert from 'node:assert/strict';
import test from 'node:test';

import { checkRun } from '../../../src/labs/term_lab/checks.mjs';
import { collectEvidence } from '../../../src/labs/term_lab/evidence.mjs';
import { listRuns, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import {
  BACKGROUND_PANIC_RECORDS, createEvidence, DIRECT_CONFIGURATION,
} from '../../fixtures/term_lab_evidence.mjs';

const createFrame = (number, key, isRepaint = false) => ({
  kind: 'frame', number, is_repaint: isRepaint, rows: [`00 term_lab frame ${number}`, `01  last event: ${key} é界`],
});
const START_FRAME = createFrame(1, 'none');

/**
 * Drives a run over a lab that logs `frames` up to readiness and `answers` for
 * each key. `screen` says which rows are seen at the look number it is given.
 */
async function drive(scenarioName, { configuration = DIRECT_CONFIGURATION, frames = [START_FRAME], answers = {},
  screen, paste = () => undefined, records: extraRecords = [], alter = () => {}, runName, readClipboards }) {
  const runs = listRuns(scenarioName, configuration);
  const run = runName === undefined ? runs[0] : runs.find(({ name }) => name === runName);
  const evidence = createEvidence(run, extraRecords);
  evidence.configuration = configuration;
  // A result that went to a file is not on the screen.
  if (run.finalText === null) evidence.looks.after.rows = [''];
  alter(evidence);
  const readyIndex = evidence.records.findIndex((record) => record.kind === 'ready');
  const endIndex = evidence.records.findIndex((record) => record.kind === 'child_exit');
  const endRecords = evidence.records.slice(endIndex, -1);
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
      if (value === 'q') { records.push(...endRecords); isEnded = true; }
      if (value === 'Enter') records.push(lineAfterExit);
    },
    async look() {
      if (isEnded) return evidence.looks.after;
      numLooks += 1;
      return { ...evidence.looks.entered, rows: screen(records, numLooks), ...paste(records, numLooks) };
    },
    readClipboards,
    waitForExit: async () => run.exitCode,
  };
  const collected = await collectEvidence(session, run);
  const finished = { ...evidence, ...collected };
  checkRun(scenarioName, run, finished);
  return { run, evidence: finished };
}

/**
 * The newest frame up to `number`: where a screen that stops updating stays.
 */
const createStuckScreen = (number) => (records) => records.findLast((record) => record.kind === 'frame' && record.number <= number).rows;
const getLastRows = (records) => records.findLast((record) => record.kind === 'frame').rows;

const createPressRecord = (code) => ({ kind: 'event', event: { kind: 'Key', code, key_kind: 'Press' } });
const REDIRECTED = { kind: 'redirected_stdout', text: `${TEXTS.result}\n` };
const typedAnswers = { x: [createPressRecord("Char('x')"), createFrame(2, "Char('x')"), createFrame(3, "Char('x')")] };
const driveRedirected = (options) => drive('redirected', { answers: typedAnswers, records: [REDIRECTED], ...options });

const createNotSeenPattern = (name) => new RegExp(`the look '${name}' never saw what it waited for, with the rows`);

test('a screen that stays at frame 1 after x fails', async () => {
  await assert.rejects(driveRedirected({ screen: createStuckScreen(1) }), createNotSeenPattern('typed'));
});

test('a later frame of the key, from a release, may be on the screen', async () => {
  await driveRedirected({ screen: getLastRows });
});

test('a resize at startup may redraw before the first look', async () => {
  await driveRedirected({ frames: [START_FRAME, createFrame(2, 'not a key', true)], screen: getLastRows,
    answers: { x: [createPressRecord("Char('x')"), createFrame(3, "Char('x')")] } });
});

test('a screen that stays at frame 1 after s fails', async () => {
  await assert.rejects(drive('child-program', {
    answers: { s: [createFrame(2, "Char('s')", true)] }, screen: createStuckScreen(1),
  }), createNotSeenPattern('resumed'));
});

const INTERRUPTED_FRAME = createFrame(2, "Char('t')");
const REPAINT_FRAME = createFrame(3, "Char('t')", true);
const drivePanic = (screen, answers = [INTERRUPTED_FRAME, REPAINT_FRAME]) => drive('panic-background', {
  answers: { t: answers, x: [createPressRecord("Char('x')")] }, records: BACKGROUND_PANIC_RECORDS, screen,
  alter: (evidence) => {
    const entered = evidence.records.find((record) => record.phase === 'entered' && record.kind === 'terminal_state');
    evidence.records.unshift({ ...entered, phase: 'after-background-panic' });
  },
});

test('a screen that shows the repaint of the panic passes', async () => {
  await drivePanic(getLastRows);
});

test('a screen that stays at frame 1 after t fails', async () => {
  await assert.rejects(drivePanic(createStuckScreen(1)), createNotSeenPattern('repainted'));
});

test('a screen that stays at the interrupted frame fails', async () => {
  await assert.rejects(drivePanic(createStuckScreen(2)), createNotSeenPattern('repainted'));
});

const RESIZE_FRAME = createFrame(2, 'not a key', true);

test('a resize after t does not end the wait for the repaint of the panic', async () => {
  const laterFrames = [createFrame(3, "Char('t')"), createFrame(4, "Char('t')", true)];
  await drivePanic((records, numLooks) => {
    if (numLooks === 3) records.push(...laterFrames);
    return getLastRows(records);
  }, [RESIZE_FRAME]);
  await assert.rejects(drivePanic(getLastRows, [RESIZE_FRAME]), createNotSeenPattern('repainted'));
});

const createMacosConfiguration = (terminal, tmux) => ({ terminal, platform: 'macos', tmux });

for (const [terminal, tmux] of [['xterm', 'none'], ['orca', 'none'], ['iterm2', 'stock']]) {
  test(`rows that cannot be read fail in ${terminal} with tmux '${tmux}'`, async () => {
    await assert.rejects(driveRedirected({
      configuration: createMacosConfiguration(terminal, tmux), screen: () => null,
    }), /the rows of '\w+' cannot be read/);
  });
}

test('rows that cannot be read pass in iTerm2 without tmux', async () => {
  await driveRedirected({ configuration: createMacosConfiguration('iterm2', 'none'), screen: () => null });
});

const PANE_FLAGS = {
  alternate_on: true, cursor_flag: false, mouse_button_flag: true, mouse_sgr_flag: true,
};
const createSwitchRecords = (phase, isOn) => [
  { kind: 'guard', phase: 'paste-switched', active_steps: isOn ? ['paste'] : [], skipped_steps: [] },
  { kind: 'terminal_state', phase, modes: {} },
];

/**
 * `isOuterPasteOnFor` says whether the outer terminal brackets pastes, given
 * whether the guard does.
 */
function switchPastes(tmuxVersion, isOuterPasteOnFor, { screen = getLastRows, hasRelease = false } = {}) {
  let numSwitches = 0;
  const isOn = () => numSwitches % 2 === 1;
  const answers = { get p() {
    numSwitches += 1;
    const number = (hasRelease ? 2 * numSwitches : numSwitches + 1);
    const release = hasRelease ? [createFrame(number + 1, "Char('p')")] : [];
    return [...createSwitchRecords('paste-switched', isOn()), createFrame(number, "Char('p')"), ...release];
  } };
  return drive('paste-switch', {
    configuration: createMacosConfiguration('xterm', 'stock'), answers, screen,
    paste: () => ({ terminalState: null, paneFlags: PANE_FLAGS, tmuxVersion, isOuterPasteOn: isOuterPasteOnFor(isOn()) }),
    alter: (evidence) => {
      evidence.measured.modes.bracketed_paste.after_enable = null;
      evidence.records.forEach((record) => { if (record.kind === 'terminal_state') record.modes = {}; });
      evidence.looks.after = { ...evidence.looks.after, terminalState: null,
        paneFlags: { ...PANE_FLAGS, alternate_on: false, cursor_flag: true, mouse_button_flag: false, mouse_sgr_flag: false } };
    },
  });
}

test('under tmux 3.3 the outer paste mode has to follow the guard', async () => {
  await switchPastes('tmux 3.3a', (isOn) => isOn);
  await assert.rejects(switchPastes('tmux 3.3a', () => false), createNotSeenPattern('on'));
  await assert.rejects(switchPastes('tmux 3.3a', () => true), createNotSeenPattern('entered'));
});

test('tmux 3.8 may keep the outer paste mode on throughout', async () => {
  await switchPastes('tmux 3.8a', () => true);
});

test('a screen that stays at the frame of an earlier paste switch fails at the next one', async () => {
  const followsGuard = (isOn) => isOn;
  await assert.rejects(switchPastes('tmux 3.3a', followsGuard, { screen: createStuckScreen(2) }), createNotSeenPattern('off'));
  await assert.rejects(switchPastes('tmux 3.3a', followsGuard, { screen: createStuckScreen(3) }), createNotSeenPattern('on-again'));
});

test('a later frame of a paste switch, from a release, may be on the screen', async () => {
  await switchPastes('tmux 3.3a', (isOn) => isOn, { hasRelease: true });
});

test('unrelated rows of a paste switch fail when its evidence is checked again', async () => {
  const { run, evidence } = await switchPastes('tmux 3.3a', (isOn) => isOn);
  ['on', 'off', 'on-again'].forEach((name) => {
    const looks = { ...evidence.looks, [name]: { ...evidence.looks[name], rows: ['Not a logged frame'] } };
    assert.throws(() => checkRun('paste-switch', run, { ...evidence, looks }),
      new RegExp(`a logged frame is whole in '${name}'`));
  });
});

test('a run that never gets ready takes no look at a frame', () => {
  ['setup-fails', 'app-step'].flatMap((name) => listRuns(name, DIRECT_CONFIGURATION))
    .filter((scenarioRun) => !scenarioRun.isReadyExpected)
    .forEach((run) => assert.deepEqual(run.steps, [], run.name));
});

test('drain requires the frame after i', async () => {
  const answers = {
    d: [createPressRecord("Char('d')"), { kind: 'drain_waiting' }],
    fgh: [{ kind: 'drained', codes: ["Char('f')", "Char('g')", "Char('h')"], has_force_quit: false }],
    i: [createPressRecord("Char('i')"), createFrame(2, "Char('i')")],
    q: [createPressRecord("Char('q')")],
  };
  await assert.rejects(drive('drain', { answers, screen: createStuckScreen(1) }), createNotSeenPattern('drained'));
  const { run, evidence } = await drive('drain', { answers, screen: getLastRows });
  assert.deepEqual(run.steps.find((step) => step.value === 'drained').drawn_for, { last_event: "Char('i')" });
  evidence.looks.drained.rows = START_FRAME.rows;
  assert.throws(() => checkRun('drain', run, evidence), /whole in 'drained'/);
});

const COPIED_TEXT = 'term_lab copy: é 界 🦀\nand a second line';
const TOO_LONG = 'OSC 52 takes 74000 bytes and the text has 74001';
const COPY_RECORD = {
  kind: 'clipboard', routes: ['osc52-plain'], route: 'osc52-plain', delivery: 'sent-unconfirmed', failures: [], error: null,
};
const REFUSED_RECORD = {
  ...COPY_RECORD, route: null, delivery: null, failures: [TOO_LONG], error: `Could not set the clipboard: ${TOO_LONG}`,
};
const COPY_OUTPUT = {
  kind: 'output', writer: 'clipboard', text: `\x1b]52;c;${Buffer.from(COPIED_TEXT).toString('base64')}\x07`,
};
const COPY_CASES = [
  {
    scenarioName: 'clipboard', clipboard: 'terminal', reads: [null, 'half', COPIED_TEXT], lastKey: 'c',
    answers: { c: [createPressRecord("Char('c')"), COPY_OUTPUT, COPY_RECORD, createFrame(2, "Char('c')")] },
  },
  {
    scenarioName: 'clipboard-refused', clipboard: 'terminal', reads: ['stale', 'half', null], lastKey: 'C',
    answers: { C: [createPressRecord("Char('C')"), REFUSED_RECORD, createFrame(2, "Char('C')")] },
  },
  {
    scenarioName: 'clipboard', runName: 'clipboard-not-allowed', configuration: createMacosConfiguration('iterm2', 'none'),
    clipboard: 'system', reads: ['stale', 'half', null], lastKey: 'b',
    answers: {
      c: [createPressRecord("Char('c')"), COPY_OUTPUT, COPY_RECORD, createFrame(2, "Char('c')")],
      b: [createPressRecord("Char('b')"), { kind: 'background', phase: 'again' }, createFrame(3, "Char('b')")],
    },
  },
];

test('a copy needs its own frame and the complete clipboard', async () => {
  for (const { reads, clipboard, lastKey, ...options } of COPY_CASES) {
    let numReads = 0;
    const readClipboards = async () => {
      numReads += 1;
      return { [clipboard]: reads[Math.min(numReads, reads.length) - 1] };
    };
    await assert.rejects(drive(options.scenarioName, {
      ...options, readClipboards, screen: createStuckScreen(1),
    }), createNotSeenPattern('copied'));
    numReads = 0;
    const { run, evidence } = await drive(options.scenarioName, { ...options, readClipboards, screen: getLastRows });
    assert.equal(numReads, 3);
    assert.deepEqual(evidence.looks.copied.clipboards, { [clipboard]: reads.at(-1) });
    assert.ok(!Object.hasOwn(evidence.looks.after, 'clipboards'));
    assert.deepEqual(run.steps.find(({ value }) => value === 'copied').drawn_for, { last_event: `Char('${lastKey}')` });
    evidence.looks.copied.rows = START_FRAME.rows;
    assert.throws(() => checkRun(options.scenarioName, run, evidence), /whole in 'copied'/);
  }
});

test('a look that never sees its clipboard says what it held', async () => {
  const [options] = COPY_CASES;
  await assert.rejects(drive(options.scenarioName, {
    ...options, screen: getLastRows, readClipboards: async () => ({ terminal: 'half' }),
  }), /and the clipboards \{"terminal":"half"\}/);
});
