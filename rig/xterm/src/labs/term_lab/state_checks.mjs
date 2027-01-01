/** Checks on the modes of the terminal, for a phase the lab logged. */

import assert from 'node:assert/strict';

/**
 * Every mode the guard can turn on: its state in force, and released where that
 * is not 2.
 */
const MODES = Object.freeze({
  'alternate-screen': [{ mode: 1049, held: 1 }],
  'hidden-cursor': [{ mode: 25, held: 2, released: 1 }],
  paste: [{ mode: 2004, held: 1 }],
  focus: [{ mode: 1004, held: 1 }],
  mouse: [{ mode: 1002, held: 1 }, { mode: 1006, held: 1 }],
});
/**
 * No step in force: what `checkNothingLeft` and the checks of a scenario
 * expect.
 */
export const NOTHING_HELD = Object.freeze(Object.fromEntries(Object.keys(MODES).map((step) => [step, false])));
// Answered as reset in every phase: 1000 shares 1002's setting, and 1003 would
// make every pointer move an event.
const RESET_MODES = [1000, 1003];

/**
 * Finds the only record of a kind and phase, for `checkAnswers`,
 * `checkNothingLeft` and the scenario checks.
 */
export function findRecord(records, kind, phase) {
  const found = records.filter((record) => record.kind === kind && record.phase === phase);
  assert.equal(found.length, 1, `one '${kind}' record of phase '${phase}'`);
  return found[0];
}

/** Whether this terminal answers about its modes, for `checkStateAnswers`. */
export function isModeAnswered({ measured }) {
  return measured.modes.bracketed_paste.after_enable !== null;
}

function checkAnsweredModes(modes, steps, phase) {
  Object.entries(steps).forEach(([step, isHeld]) => {
    if (isHeld === null) return;
    MODES[step].forEach(({ mode, held, released = 2 }) => {
      const state = modes[mode];
      const label = `${phase}: mode ${mode} of '${step}'`;
      assert.ok(state !== undefined, `${label} has no answer`);
      if (isHeld) assert.equal(state, held, label);
      else assert.equal(state, released, label);
    });
  });
  RESET_MODES.forEach((mode) => assert.equal(modes[mode], 2, `${phase}: mode ${mode}`));
}

/**
 * Checks what the terminal answered in one state record about each step of
 * `steps`, which says for each whether it is in force, or `null` for one that
 * is not checked. `checkAnswers` and the paste switch check use it.
 */
export function checkStateAnswers(evidence, { modes }, phase, steps) {
  if (isModeAnswered(evidence)) checkAnsweredModes(modes, steps, phase);
  else assert.deepEqual(modes, {}, `${phase}: this terminal was measured to answer nothing`);
}

/**
 * The same check for the only state record of a phase, for the scenario checks
 * and `checkNothingLeft`.
 */
export function checkAnswers(evidence, phase, steps) {
  checkStateAnswers(evidence, findRecord(evidence.records, 'terminal_state', phase), phase, steps);
}

function checkHeldTerminal(state, steps, { platform }, name) {
  assert.equal(state.isCursorHidden, steps['hidden-cursor'], `${name}: hidden cursor`);
  if (platform === 'windows') {
    assert.equal(state.bracketedPasteMode, false, `${name}: ConPTY has no whole pastes`);
    if (steps.mouse) assert.equal(state.mouseTrackingMode, 'any', `${name}: mouse through ConPTY`);
    return;
  }
  assert.equal(state.activeBuffer === 'alternate', steps['alternate-screen'], `${name}: alternate screen`);
  assert.equal(state.bracketedPasteMode, steps.paste, `${name}: whole pastes`);
  assert.equal(state.sendFocusMode, steps.focus, `${name}: focus`);
  if (steps.mouse !== null) assert.equal(state.mouseTrackingMode, steps.mouse ? 'drag' : 'none', `${name}: mouse`);
}

function checkHeldPane(flags, steps, name) {
  assert.equal(flags.alternate_on, steps['alternate-screen'], `${name}: alternate screen of the pane`);
  assert.equal(flags.cursor_flag, !steps['hidden-cursor'], `${name}: cursor of the pane`);
  if (steps.mouse !== null) {
    assert.equal(flags.mouse_button_flag, steps.mouse, `${name}: mouse of the pane`);
    assert.equal(flags.mouse_sgr_flag, steps.mouse, `${name}: mouse encoding of the pane`);
  }
}

/**
 * Checks the modes seen from outside in the look `name`, where they can be
 * seen. The scenario checks and `checkNothingLeft` use it.
 */
export function checkLook({ looks, configuration }, name, steps) {
  const { terminalState, paneFlags } = looks[name];
  if (terminalState !== null) checkHeldTerminal(terminalState, steps, configuration, name);
  if (paneFlags !== null) checkHeldPane(paneFlags, steps, name);
}

/** Checks that the lab left the terminal as it found it. */
export function checkNothingLeft(evidence) {
  const { records, looks, configuration } = evidence;
  const lineSettingsBefore = findRecord(records, 'line_settings', 'before');
  const lineSettingsAfter = findRecord(records, 'line_settings', 'after');
  assert.equal(lineSettingsAfter.every_setting, lineSettingsBefore.every_setting, 'line settings before and after');
  assert.ok(lineSettingsAfter.is_echo && lineSettingsAfter.is_line_mode, 'typed text is echoed and read by line');
  checkAnswers(evidence, 'after', NOTHING_HELD);
  const { keyboard_flags: keyboardFlags } = findRecord(records, 'terminal_state', 'after');
  assert.equal(keyboardFlags, evidence.measured.kitty_keyboard.popped_flags, `keyboard flags left: ${keyboardFlags}`);
  const { terminalState } = looks.after;
  const seenSteps = configuration.platform === 'windows' ? { ...NOTHING_HELD, focus: null } : NOTHING_HELD;
  checkLook(evidence, 'after', seenSteps);
  if (terminalState === null) return;
  // On Windows too: only the screen held during the run has not been measured
  // there.
  assert.equal(terminalState.activeBuffer, 'normal', 'screen of the terminal');
  assert.equal(terminalState.mouseTrackingMode, 'none', 'mouse of the terminal');
}
