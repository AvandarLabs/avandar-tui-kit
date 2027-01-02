/**
 * What a run writes into its own directory about itself: the command and the
 * terminal it asked for, proof that the pane ran it, what the terminal showed
 * when it did not end well, and the times a timed batch was live.
 */

import fs from 'node:fs';
import path from 'node:path';

import { toShellQuoted } from '../../../xterm/src/shell_quote.mjs';

/** Both marks, whole, once each and in order. */
const INTERVAL_PATTERN = /^ready ([0-9]+)\nend ([0-9]+)\n$/;
/** How many probes the proof runs at once. */
const GROUP_SIZE = 4;

/** Names a proof group, for the runners of that group only. */
export const PROOF_ENVIRONMENT = 'TUIKIT_PROOF_LANE';

/** The lane `{ group, id, endpoint, record }` that this runner is, or null. */
export function readProofLane(environment) {
  const text = environment[PROOF_ENVIRONMENT];
  return text === undefined ? null : JSON.parse(text);
}

/** Tells the gate in the pane, through the run directory, which group to join. */
export function recordProofRequest(directory, { group, id, endpoint }) {
  fs.writeFileSync(path.join(directory, 'proof.json'), JSON.stringify({ group, id, endpoint }));
}

/** Writes `run.json` or `finished.json` where the group's coordinator reads them. */
export function recordProofState(record, fileName, state) {
  const target = path.join(record, fileName);
  // Renamed into place, so the coordinator never reads half of it.
  fs.writeFileSync(`${target}.partial`, JSON.stringify(state));
  fs.renameSync(`${target}.partial`, target);
}

/** Writes `command.txt` and `session.json` before the terminal is asked for. */
export function recordCreateStart(directory, command) {
  fs.writeFileSync(path.join(directory, 'command.txt'), command);
  writeSessionRecord(directory, { createStartedAt: new Date().toISOString() });
}

/** Adds the terminal's handle to `session.json`. */
export function recordCreateReturn(directory, handle) {
  const record = JSON.parse(fs.readFileSync(path.join(directory, 'session.json'), 'utf8'));
  writeSessionRecord(directory, { ...record, createReturnedAt: new Date().toISOString(), handle });
}

function writeSessionRecord(directory, record) {
  fs.writeFileSync(path.join(directory, 'session.json'), `${JSON.stringify(record)}\n`);
}

/**
 * The shell words that go first in the pane. They name the run directory once,
 * as `$d`, to keep the typed command short, and write the start marker: the
 * pane's process ID and the time.
 */
export function buildStartMarkerPrefix(directory) {
  return `d=${toShellQuoted(directory)};echo $$ $(date +%s) >"$d/started"; `;
}

/** Why a terminal that ended left no exit status. */
export function describeMissingStatus(directory) {
  return fs.existsSync(path.join(directory, 'started'))
    ? 'the program exited without recording an exit status'
    : 'the pane command never started: the terminal ended without its start marker'
      + ' (under tmux, tmux itself may have failed to start)';
}

/**
 * Writes what the terminal shows to `screen.json`, before it is closed. A
 * driver that cannot read it is passed over, and a failure is only reported.
 */
export async function saveTerminalText(driver, handle, directory) {
  if (driver.readTranscripts === undefined) return;
  try {
    const transcripts = await driver.readTranscripts(handle);
    fs.writeFileSync(path.join(directory, 'screen.json'), `${JSON.stringify(transcripts, null, 2)}\n`);
  } catch (error) {
    process.stderr.write(`\u26a0\ufe0f Could not save what the terminal shows: ${error.message}\n`);
  }
}

/**
 * Appends `<mark> <ns>` from the host's monotonic clock, which all share, and
 * returns that time.
 *
 * The end mark is taken by a process that starts only after the program has
 * ended, so it is taken slightly late, which lengthens the interval. An overlap
 * with a very small margin is therefore inconclusive.
 */
export function appendIntervalMark(intervalPath, mark) {
  const time = process.hrtime.bigint();
  fs.appendFileSync(intervalPath, `${mark} ${time}\n`);
  return time;
}

/**
 * Writes the `ATK30_INTERVAL` line of a batch to stderr. Throws unless the pane
 * left exactly one ready time and one later end time.
 */
export function reportInterval(intervalPath) {
  const text = fs.existsSync(intervalPath) ? fs.readFileSync(intervalPath, 'utf8') : '';
  const [, ready, end] = text.match(INTERVAL_PATTERN) ?? [];
  if (ready === undefined || BigInt(ready) >= BigInt(end)) {
    throw new Error(`the batch has no live interval: its marks are ${JSON.stringify(text)}`);
  }
  process.stderr.write(`ATK30_INTERVAL ${ready} ${end}\n`);
}

/**
 * Throws unless there are four `{ ready, end }` intervals that were all live at
 * one time. This is a testable mirror of the inline check in the proof of
 * docs/tmux-color-answers.md; that check stays the authoritative one.
 */
export function assertFourWayOverlap(intervals) {
  if (intervals.length !== GROUP_SIZE) throw new Error('a group needs four intervals');
  const isAfterAnEnd = ({ ready }) => intervals.some(({ end }) => ready >= end);
  if (intervals.some(isAfterAnEnd)) {
    const listed = intervals.map(({ ready, end }) => `${ready}-${end}`).join(', ');
    throw new Error(`no four-way overlap: ${listed}`);
  }
}
