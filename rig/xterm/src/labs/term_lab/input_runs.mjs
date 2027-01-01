/** The runs that read and ask: pastes, typed keys, colors. */

import { createLookStep, createPressStep, createRun, FULL_MODES, PRESSED } from './run_parts.mjs';

export const INPUT_SCENARIO_SUMMARIES = Object.freeze({
  paste: 'A paste arrives as one event, and typed keys stay keys',
  drain: 'Keys typed ahead are thrown away, and Ctrl+Q among them quits',
  background: 'The background color, or nothing where the terminal does not answer',
  'background-typing': 'Keys typed while waiting for the color arrive in order',
  'background-late': 'A late answer is swallowed and still reported',
});

const LONG_TEXT = Array.from(
  { length: 120 }, (_, index) => `${String(index).padStart(3, '0')} é 界 a line of a long paste`).join('\n');

/** Keys that mean nothing to the lab: one fewer than the shortest paste. */
const TYPED_KEYS = 'fghijkl';

const FENCE = createPressStep('F2', { kind: 'fence' });
const paste = (text) => ({
  action: 'paste', value: text, until: { kind: 'event', event: { kind: 'Paste' } },
});
const type = (keys, until = null) => ({ action: 'type', value: keys, until });

function listPasteRuns({ platform }) {
  // The Windows console takes seven characters at once, as a short paste does.
  const typeKeys = platform === 'windows' ? { ...type(TYPED_KEYS), action: 'paste' } : type(TYPED_KEYS);
  return [
    createRun('paste', {
      steps: [
        paste('one line'), paste('first line\nsecond line\n\nfourth line'), paste('é ñ 界 你好 ─ ü'),
        typeKeys, FENCE, createPressStep('q'),
      ],
    }),
    createRun('paste-emoji', { steps: [paste('a crab 🦀 and its text'), FENCE, createPressStep('q')] }),
    // Where a paste arrives as keys, a busy machine may pause for longer than an app would wait.
    createRun('paste-long', { args: ['--paste-gap', '2000'], steps: [paste(LONG_TEXT), FENCE, createPressStep('q')] }),
    // The same everywhere: with whole pastes off, every terminal types a paste.
    createRun('paste-as-keys', {
      args: ['--without', 'paste', '--paste-gap', '2000'],
      modes: { ...FULL_MODES, paste: false },
      steps: [paste(LONG_TEXT), FENCE, createPressStep('q')],
    }),
  ];
}

/**
 * What the lab counts once f, Ctrl+Q and g have all arrived. It counts bytes, or
 * on Windows half the console records.
 */
function countForceQuitKeys({ terminal, platform, tmux }) {
  // The console also has a press and a release of Ctrl.
  if (platform === 'windows') return 4;
  // iTerm2 itself has the lab's keyboard flags, so Ctrl+Q is eight bytes.
  return terminal === 'iterm2' && tmux === 'none' ? 10 : 3;
}

function listDrainRuns(configuration) {
  const createArgs = (count) => ['--drain-after', String(count)];
  const waitForKeys = createPressStep('d', { kind: 'drain_waiting' });
  const drained = { kind: 'drained' };
  return [
    createRun('drain', {
      args: createArgs(3), steps: [waitForKeys, type('fgh', drained), createPressStep('i', PRESSED), createLookStep('drained', { last_event: "Char('i')" }), createPressStep('q')],
    }),
    // The lab ends by itself, and the key after Ctrl+Q does not reach the shell.
    createRun('drain-force-quit', {
      args: createArgs(countForceQuitKeys(configuration)),
      steps: [waitForKeys, createPressStep('f'), createPressStep('Control+q'), createPressStep('g', drained)],
    }),
  ];
}

/** Waits for as long as it takes where an answer is known to come. */
const waitForAnswer = (measured, milliseconds) => (
  measured.background_color.answered ? ['--background-wait', String(milliseconds)] : []);

const BACKGROUND_RUN_LISTS = Object.freeze({
  background: (configuration, measured) => [createRun('background', {
    args: ['--ask-background', ...waitForAnswer(measured, 10_000)],
    steps: [createPressStep('b', { kind: 'background', phase: 'again' }), FENCE, createPressStep('q')],
  })],
  'background-typing': () => [createRun('background-typing', {
    args: ['--background-wait', '2000'],
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background_query', phase: 'again' }),
      type('fgh'), createPressStep('Escape', { kind: 'event', event: { code: 'Esc' } }), FENCE, createPressStep('q'),
    ],
  })],
  'background-late': () => [createRun('background-late', {
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background', phase: 'late' }), FENCE, createPressStep('q'),
    ],
  })],
});

export const INPUT_RUN_LISTS = Object.freeze({
  paste: listPasteRuns,
  drain: listDrainRuns,
  ...BACKGROUND_RUN_LISTS,
});
