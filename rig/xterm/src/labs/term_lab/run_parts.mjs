/** What the scenarios of the terminal laboratory build their runs from. */

/** What the lab prints, and what the harness types after it has ended. */
export const TEXTS = Object.freeze({
  result: 'term_lab result: é 界 🦀',
  child: 'term_lab child: é 界 🦀',
  interfaceError: 'the interface was told to fail',
  interfacePanic: 'the interface was told to panic',
  backgroundPanic: 'the worker was told to panic',
  writerError: 'the writer was told to fail',
  appStepError: 'the app step was told to fail',
  afterExit: 'typed after the exit',
});

/** The modes the full profile holds. */
export const FULL_MODES = Object.freeze({
  'alternate-screen': true, 'hidden-cursor': true, paste: true, focus: true, mouse: true,
});

export const createPressStep = (key, until = null) => ({ action: 'press', value: key, until });
/**
 * Waits until a frame is on the screen, one drawn for a key if named, and keeps
 * what is seen.
 */
export const createLookStep = (name, drawnFor = null) => ({ action: 'look', value: name, drawn_for: drawnFor });
export const PRESSED = Object.freeze({ kind: 'event', event: { kind: 'Key', key_kind: 'Press' } });

/**
 * Fills in what most runs share: the full profile, a first look at the frame,
 * and a normal end that shows the result.
 */
export function createRun(name, overrides = {}) {
  const { args = [], steps = [createPressStep('q')], ...rest } = overrides;
  return {
    name,
    args: ['--supervise', ...args],
    isReadyExpected: true,
    modes: FULL_MODES,
    steps: rest.isReadyExpected === false ? steps : [createLookStep('entered'), ...steps],
    exitCode: 0,
    finalText: TEXTS.result,
    ...rest,
  };
}
