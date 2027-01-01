/**
 * What a run writes into its own directory about itself: the command and the
 * terminal it asked for, proof that the pane ran it, what the terminal showed
 * when it did not end well, and the times a timed batch was live.
 *
 * As a script, in a pane: `node run_record.mjs <interval-file> <mark>`.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { toShellQuoted } from '../../../xterm/src/shell_quote.mjs';

export const RUN_RECORD_PATH = fileURLToPath(import.meta.url);

/** Both marks, whole, once each and in order. */
const INTERVAL_PATTERN = /^ready ([0-9]+)\nend ([0-9]+)\n$/;
const GROUP_SIZE = 4;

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

/** The shell words that go first in the pane: its process ID and the time. */
export function buildStartMarkerPrefix(directory) {
  return `echo $$ $(date +%s) >${toShellQuoted(path.join(directory, 'started'))}; `;
}

/** Why a terminal that ended left no exit status. */
export function describeMissingStatus(directory) {
  return fs.existsSync(path.join(directory, 'started'))
    ? 'the program exited without recording an exit status'
    : 'the terminal never ran its command: it ended without writing the start marker';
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

/** Appends `<mark> <ns>` from the host's monotonic clock, which all share. */
export function appendIntervalMark(intervalPath, mark) {
  fs.appendFileSync(intervalPath, `${mark} ${process.hrtime.bigint()}\n`);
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
 * one time, as the proof of docs/tmux-color-answers.md requires of a group.
 */
export function assertFourWayOverlap(intervals) {
  if (intervals.length !== GROUP_SIZE) throw new Error('a group needs four intervals');
  const isAfterAnEnd = ({ ready }) => intervals.some(({ end }) => ready >= end);
  if (intervals.some(isAfterAnEnd)) {
    const listed = intervals.map(({ ready, end }) => `${ready}-${end}`).join(', ');
    throw new Error(`no four-way overlap: ${listed}`);
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fs.realpathSync(RUN_RECORD_PATH)) {
  appendIntervalMark(process.argv[2], process.argv[3]);
}
