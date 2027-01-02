/**
 * What each scenario of the terminal laboratory runs, as plain data: the
 * options of the lab, and what a person would then do with it. Every driver
 * reads this, so a scenario is written once for all terminals.
 */

import { INPUT_RUN_LISTS, INPUT_SCENARIO_SUMMARIES } from './input_runs.mjs';
import { createLookStep, createPressStep, createRun, FULL_MODES, PRESSED, TEXTS } from './run_parts.mjs';
export { TEXTS };

/** Every scenario with one line about it, in the order `all` runs them. */
export const SCENARIO_SUMMARIES = Object.freeze({
  'exit-clean': 'No mode is left on after q',
  'exit-error': 'No mode is left on after an error',
  'exit-panic': 'A panic gives the terminal back before its message prints',
  'setup-fails': 'A setup that fails halfway undoes what it did',
  redirected: 'Drawing on stderr and on the terminal itself, with stdout in a file',
  inline: 'A prompt on the shell\'s own lines, with no new screen',
  'child-program': 'Giving the terminal to another program and taking it back',
  'panic-background': 'A panic on another thread changes no mode and leaves no text',
  'panic-other-thread': 'A panic on the interface\'s thread, claimed and not',
  'app-step': 'The app\'s own step comes last, goes first and may fail',
  'paste-switch': 'Whole pastes turned on and off while running',
  mouse: 'A click arrives, and none does after the exit',
  focus: 'Losing and gaining focus arrive where the terminal reports them',
  'keyboard-flags': 'Keyboard flags where the terminal has them, and none left behind',
  ...INPUT_SCENARIO_SUMMARIES,
});

const EVERYWHERE = Object.freeze({
  terminals: ['xterm', 'orca', 'iterm2'], tmux: ['none', 'stock', 'full'], platforms: ['linux', 'macos', 'windows'],
});
const LIMITS = Object.freeze({
  // Orca's command line cannot paste.
  paste: { terminals: ['xterm', 'iterm2'] },
  // Only the browser's terminal can be told to answer late.
  'background-late': { terminals: ['xterm'], tmux: ['none'], platforms: ['linux', 'macos'] },
  'clipboard-refused': { terminals: ['xterm'], platforms: ['linux', 'macos'] },
  'clipboard-tools': { terminals: ['xterm', 'iterm2'], tmux: ['none'] },
  // Only the browser's terminal is resized by the harness.
  resize: { terminals: ['xterm'], platforms: ['linux', 'macos'] },
});

/** The scenarios of one kind of terminal, each with where it applies. */
export function listScenarios(terminal) {
  return Object.entries(SCENARIO_SUMMARIES)
    .map(([name, summary]) => ({ name, summary, ...EVERYWHERE, ...LIMITS[name] }))
    .filter(({ terminals }) => terminals.includes(terminal));
}

/** The cell every click goes to. */
export const CLICKED_CELL = Object.freeze({ column: 4, row: 4 });

/** What happens once the lab has given the terminal back and reads one line. */
export const STEPS_AFTER_EXIT = Object.freeze([
  { action: 'paste', value: TEXTS.afterExit },
  { action: 'click', value: CLICKED_CELL },
  { action: 'blur' },
  { action: 'focus' },
  createPressStep('Enter', { kind: 'line_after_exit' }),
]);

const PANIC_END = Object.freeze({ exitCode: 101, finalText: TEXTS.interfacePanic });
const APP_STEP_MODES = Object.freeze({ ...FULL_MODES, mouse: null });
const PASTE_OFF_MODES = Object.freeze({ ...FULL_MODES, paste: false });

function listRedirectedRuns() {
  return ['stderr', 'tty'].map((screen) => createRun(`redirected-${screen}`, {
    args: ['--screen', screen, '--redirect-stdout'],
    // A key that arrives with no Enter shows that raw mode holds.
    steps: [createPressStep('x', PRESSED), createLookStep('typed', { last_event: "Char('x')" }), createPressStep('q')],
    // The result is in the file, so nothing of the lab is left on the screen.
    finalText: null,
  }));
}

function listSetupFailures({ platform }) {
  // The Windows console gets no sequence for anything after the cursor.
  const steps = platform === 'windows' ? ['alternate-screen'] : ['alternate-screen', 'keyboard-flags'];
  return steps.map((step) => createRun(`setup-fails-after-${step}`, {
    args: ['--fail-after', step], isReadyExpected: false, steps: [],
    exitCode: 1, finalText: TEXTS.writerError,
  }));
}

function listOtherThreadRuns() {
  return ['other', 'other-claimed'].map((thread) => createRun(`interface-thread-${thread}`, {
    args: ['--ui-thread', thread], steps: [createPressStep('!')], exitCode: 1, finalText: TEXTS.interfacePanic,
  }));
}

function listAppStepRuns() {
  const sharedOverrides = { modes: APP_STEP_MODES };
  return [
    createRun('app-step', { ...sharedOverrides, args: ['--app-step', '--log-output'] }),
    createRun('app-step-panic', {
      ...sharedOverrides, ...PANIC_END, args: ['--app-step', '--log-output'], steps: [createPressStep('!')],
    }),
    createRun('app-step-enter-fails', {
      ...sharedOverrides, args: ['--app-step=fail', '--log-output'], isReadyExpected: false, steps: [],
      exitCode: 1, finalText: TEXTS.appStepError,
    }),
    createRun('app-step-leave-fails', { ...sharedOverrides, args: ['--app-step=fail-leave', '--log-output'] }),
  ];
}

function listPasteRuns() {
  const sharedOverrides = { args: ['--without', 'paste'], modes: PASTE_OFF_MODES, isOuterPasteMatched: true };
  const switchPaste = (name, switchNumber) => [
    createPressStep('p', { kind: 'terminal_state', phase: 'paste-switched' }),
    createLookStep(name, { last_event: "Char('p')", paste_switch: switchNumber }),
  ];
  return [
    createRun('paste-switch', {
      ...sharedOverrides,
      steps: [...switchPaste('on', 1), ...switchPaste('off', 2), ...switchPaste('on-again', 3), createPressStep('q')],
    }),
    createRun('paste-switch-panic', { ...sharedOverrides, ...PANIC_END, steps: [...switchPaste('on', 1), createPressStep('!')] }),
  ];
}

/**
 * Orca's command line sends text only: no pointer, no focus and no Shift+Enter.
 */
const canSendTextOnly = ({ terminal }) => terminal === 'orca';

function listMouseRuns(configuration) {
  const click = {
    action: 'click', value: CLICKED_CELL, until: { kind: 'event', event: { mouse_kind: 'Up(Left)' } },
  };
  return [createRun('mouse', { steps: [...(canSendTextOnly(configuration) ? [] : [click]), createPressStep('q')] })];
}

function listFocusRuns(configuration) {
  if (canSendTextOnly(configuration)) return [createRun('focus')];
  // tmux passes focus on only when its configuration says so.
  const expect = (kind) => (configuration.tmux === 'stock' ? null : { kind: 'event', event: { kind } });
  return [createRun('focus', {
    steps: [
      { action: 'blur', until: expect('FocusLost') },
      { action: 'focus', until: expect('FocusGained') },
      createPressStep('F2', { kind: 'fence' }),
      createPressStep('q'),
    ],
  })];
}

const RUN_LISTS = Object.freeze({
  'exit-clean': () => [createRun('exit-clean')],
  'exit-error': () => [createRun('exit-error', {
    steps: [createPressStep('e')], exitCode: 1, finalText: TEXTS.interfaceError,
  })],
  'exit-panic': () => [createRun('exit-panic', { ...PANIC_END, steps: [createPressStep('!')] })],
  'setup-fails': listSetupFailures,
  redirected: listRedirectedRuns,
  inline: () => [createRun('inline', {
    args: ['--profile', 'inline', '--log-output'],
    modes: { 'alternate-screen': false, 'hidden-cursor': false, paste: true, focus: false, mouse: false },
    steps: [createPressStep('x', PRESSED), createLookStep('typed', { last_event: "Char('x')" }), createPressStep('q')],
  })],
  'child-program': () => [createRun('child-program', {
    args: ['--log-output'],
    steps: [createPressStep('s', { kind: 'frame', is_repaint: true }), createLookStep('resumed', { last_event: "Char('s')", is_repaint: true }), createPressStep('q')],
  })],
  'panic-background': () => [createRun('panic-background', {
    args: ['--log-output'],
    steps: [
      createPressStep('t', { kind: 'frame', is_repaint: true }), createLookStep('repainted', { last_event: "Char('t')", is_repaint: true }),
      createPressStep('x', PRESSED), createPressStep('q'),
    ],
  })],
  'panic-other-thread': listOtherThreadRuns,
  'app-step': listAppStepRuns,
  'paste-switch': listPasteRuns,
  mouse: listMouseRuns,
  focus: listFocusRuns,
  'keyboard-flags': (configuration) => [createRun('keyboard-flags', {
    steps: [
      ...(canSendTextOnly(configuration) ? [] : [createPressStep('Shift+Enter', { kind: 'event', event: { code: 'Enter' } })]),
      createPressStep('q'),
    ],
  })],
  ...INPUT_RUN_LISTS,
});

/**
 * Lists the runs of a scenario in a `{ terminal, platform, tmux }` configuration
 * whose terminal was measured to give the answers in `measured`.
 */
export function listRuns(scenarioName, configuration, measured) {
  return RUN_LISTS[scenarioName](configuration, measured);
}
