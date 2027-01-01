/**
 * Drives one run of the terminal laboratory and collects what there is to
 * check.
 */

import assert from 'node:assert/strict';

import { isTmux33Version } from '../../tmux_version.mjs';
import { STEPS_AFTER_EXIT } from './runs.mjs';

const LOOK_INTERVAL_MS = 50;

/** Checks whether `value` has every field of `pattern`, at any depth. */
export function matchesPattern(value, pattern) {
  if (pattern === null || typeof pattern !== 'object') return value === pattern;
  return value !== null && typeof value === 'object'
    && Object.entries(pattern).every(([key, expected]) => matchesPattern(value[key], expected));
}

/**
 * Checks whether a look shows what it should: the last frame row by row, or one
 * text on the shell's screen. A terminal whose rows cannot be read shows it.
 * The checks, `isFrameShown` and `collectEvidence` judge a look with it.
 */
export function isShown(look, { frameRows = null, text = null }) {
  if (look.rows === null) return true;
  const rows = look.rows.map((row) => row.trimEnd());
  if (text !== null) return rows.some((row) => row.includes(text));
  if (frameRows === null) return true;
  // A prompt is one row somewhere on the screen, and a frame is all of it.
  return frameRows.length === 1
    ? rows.includes(frameRows[0])
    : frameRows.every((row, index) => row === (rows[index] ?? '')) && rows.length <= frameRows.length;
}

/**
 * The records after the paste switch of that number, from 1, and none before it
 * happened.
 */
function listRecordsAfterSwitch(records, switchNumber) {
  const switched = records.filter(
    (record) => record.kind === 'terminal_state' && record.phase === 'paste-switched')[switchNumber - 1];
  return switched === undefined ? [] : records.slice(records.indexOf(switched) + 1);
}

/**
 * Whether a look shows a logged frame, from the first drawn for the key it is
 * `drawnFor`, if any, and after the paste switch it names. The wait of a step
 * and `checkFrameSeen` share it.
 */
export function isFrameShown(look, records, drawnFor = null) {
  const searchedRecords = drawnFor?.paste_switch === undefined
    ? records : listRecordsAfterSwitch(records, drawnFor.paste_switch);
  const frames = searchedRecords.filter((record) => record.kind === 'frame');
  const firstFrameIndex = drawnFor === null ? 0 : frames.findIndex((frame) => (!drawnFor.is_repaint || frame.is_repaint)
    && frame.rows.some((row) => row.includes(`last event: ${drawnFor.last_event}`)));
  return firstFrameIndex >= 0 && frames.slice(firstFrameIndex).some((frame) => isShown(look, { frameRows: frame.rows }));
}

/**
 * Looks until the terminal has caught up, and returns the last look either way.
 */
async function lookUntil(session, isExpected, clipboards = null) {
  const sample = async () => {
    const look = await session.look();
    if (clipboards === null) return look;
    return { ...look, clipboards: await session.readClipboards(Object.keys(clipboards)) };
  };
  const deadline = Date.now() + session.timeoutMs;
  let look = await sample();
  while (!isExpected(look) && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, LOOK_INTERVAL_MS));
    look = await sample();
  }
  return look;
}

async function takeStep(session, run, step, looks) {
  if (step.action === 'look') {
    const isExpected = (look) => {
      if (step.clipboards && !matchesPattern(look.clipboards, step.clipboards)) return false;
      const records = session.readRecords();
      // tmux 3.3's client follows its pane, so its pastes are the guard's.
      return isFrameShown(look, records, step.drawn_for) && !(run.isOuterPasteMatched && isTmux33Version(look.tmuxVersion)
        && look.isOuterPasteOn !== records.findLast((record) => record.kind === 'guard').active_steps.includes('paste'));
    };
    const look = await lookUntil(session, isExpected, step.clipboards);
    assert.ok(isExpected(look), `${run.name}: the look '${step.value}' never saw what it waited for, `
      + `with the rows ${JSON.stringify(look.rows)} and the clipboards ${JSON.stringify(look.clipboards)}`);
    looks[step.value] = look;
    return;
  }
  const numRecords = session.readRecords().length;
  await session.act(step);
  if (step.until) {
    await session.waitForRecords(
      (records) => records.slice(numRecords).find((record) => matchesPattern(record, step.until)),
      `${JSON.stringify(step.until)} after ${step.action} ${JSON.stringify(step.value ?? '')}`,
    );
  }
}

/**
 * Checks whether the outer terminal and tmux are back at the shell's modes.
 * tmux 3.3 turns its client's pastes off some time after the pane's, and passes
 * the brackets of a pasted text on to a pane that no longer asks for them, so
 * they are waited for. 3.8 leaves them on while its client is attached.
 */
export function isShellState({ terminalState, paneFlags, isOuterPasteOn = false, tmuxVersion = null }) {
  const isTerminalClean = terminalState === null || (
    terminalState.activeBuffer === 'normal' && !terminalState.isCursorHidden
    && terminalState.mouseTrackingMode === 'none' && !terminalState.bracketedPasteMode);
  const isPaneClean = paneFlags === null || (
    paneFlags.cursor_flag && !paneFlags.alternate_on && !paneFlags.mouse_any_flag
    && !paneFlags.mouse_button_flag && !paneFlags.mouse_standard_flag && !paneFlags.mouse_sgr_flag);
  return isTerminalClean && isPaneClean && !(isOuterPasteOn && isTmux33Version(tmuxVersion));
}

/**
 * Runs the lab as `run` says over a driver's session, and returns its records,
 * each look at the screen by name, and the exit code. `after` is the look once
 * the lab has ended. `runTermScenario` checks what it returns.
 */
export async function collectEvidence(session, run) {
  const looks = {};
  if (run.isReadyExpected) await session.waitForReady();
  for (const step of run.steps) await takeStep(session, run, step, looks);
  await session.waitForRecords(
    (records) => records.find((record) => record.kind === 'supervised'), 'the end of the lab');
  looks.after = await lookUntil(session, (look) => (
    isShellState(look) && isShown(look, { text: run.finalText })));
  for (const step of STEPS_AFTER_EXIT) await takeStep(session, run, step, looks);
  const exitCode = await session.waitForExit();
  return { records: session.readRecords(), looks, exitCode };
}
