/** Drives one run of the terminal laboratory and collects what there is to check. */

import { isTmux33Version } from '../../tmux_version.mjs';
import { STEPS_AFTER_EXIT } from './runs.mjs';

const LOOK_INTERVAL_MS = 50;

/** Checks whether `value` has every field of `pattern`, at any depth. */
export function matchesPattern(value, pattern) {
  if (pattern === null || typeof pattern !== 'object') return value === pattern;
  return value !== null && typeof value === 'object'
    && Object.entries(pattern).every(([key, expected]) => matchesPattern(value[key], expected));
}

/** The rows of the last frame the lab says it drew, or `null` before the first. */
export function findLastFrameRows(records) {
  return records.findLast((record) => record.kind === 'frame')?.rows ?? null;
}

/**
 * Checks whether a look shows what it should: the last frame row by row, or one
 * text on the shell's screen. A terminal whose rows cannot be read shows it.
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

/** Looks until the terminal has caught up, and returns the last look either way. */
async function lookUntil(session, isExpected) {
  const deadline = Date.now() + session.timeoutMs;
  let look = await session.look();
  while (!isExpected(look) && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, LOOK_INTERVAL_MS));
    look = await session.look();
  }
  return look;
}

async function takeStep(session, step, looks) {
  if (step.action === 'look') {
    looks[step.value] = await lookUntil(session, (look) => (
      isShown(look, { frameRows: findLastFrameRows(session.readRecords()) })));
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
 * the lab has ended.
 */
export async function collectEvidence(session, run) {
  const looks = {};
  if (run.isReadyExpected) await session.waitForReady();
  for (const step of run.steps) await takeStep(session, step, looks);
  await session.waitForRecords(
    (records) => records.find((record) => record.kind === 'supervised'), 'the end of the lab');
  looks.after = await lookUntil(session, (look) => (
    isShellState(look) && isShown(look, { text: run.finalText })));
  for (const step of STEPS_AFTER_EXIT) await takeStep(session, step, looks);
  const exitCode = await session.waitForExit();
  return { records: session.readRecords(), looks, exitCode };
}
