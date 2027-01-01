/**
 * Runs in a tmux pane ahead of its program, and ends once tmux answers a
 * background color query.
 *
 * tmux answers a pane's `OSC 11` from what the outer terminal told the attached
 * client. Until that answer arrives it drops the query without a reply, and it
 * never answers it later, so a program that asks right after the attach can
 * get no color at all.
 */

import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

import { isTmux33Version } from '../../../xterm/src/tmux_version.mjs';
import { appendIntervalMark } from './run_record.mjs';

// The device attributes query behind it is always answered, and in order.
const COLOR_QUERY = '\x1b]11;?\x07\x1b[c';
// All three channels, ended by BEL or ST (ESC backslash).
const COLOR_REPLY_PATTERN = /\x1b\]11;rgb:[0-9a-fA-F]{1,4}(?:\/[0-9a-fA-F]{1,4}){2}(?:\x07|\x1b\\)/;
const DEVICE_REPLY_PATTERN = /\x1b\[\?[0-9;]*c/;

/**
 * Asks `terminal` (`write(text)` and `onData(listener)`) for its background
 * color until it answers, asking again each time the device reply comes back
 * without a complete color value before it. Rejects after `timeoutMs`.
 */
export function waitForColorAnswer(terminal, timeoutMs) {
  return new Promise((resolve, reject) => {
    let received = '';
    let isDone = false;
    const timer = setTimeout(() => {
      isDone = true;
      reject(new Error(`tmux gave no background color answer within ${timeoutMs}ms`));
    }, timeoutMs);
    terminal.onData((chunk) => {
      received += chunk;
      if (isDone || !DEVICE_REPLY_PATTERN.test(received)) return;
      if (COLOR_REPLY_PATTERN.test(received)) {
        isDone = true;
        clearTimeout(timer);
        resolve();
        return;
      }
      received = '';
      terminal.write(COLOR_QUERY);
    });
    terminal.write(COLOR_QUERY);
  });
}

/**
 * Whether the pane has colors to wait for. It has none without a terminal, or
 * under tmux 3.3, which never asks the outer terminal for its colors.
 */
export function isColorWaitNeeded({ isTerminal, tmuxVersion }) {
  return isTerminal && !isTmux33Version(`tmux ${tmuxVersion}`);
}

/**
 * `<timeout-ms> [interval-file]` runs the gate, and marks the ready time of a
 * timed batch once it passed. `end <interval-file>` marks its end time, which
 * this script does so that the typed command names one script.
 */
async function main([timeoutText, intervalPath]) {
  if (timeoutText === 'end') {
    appendIntervalMark(intervalPath, 'end');
    return 0;
  }
  const status = await passGate(timeoutText);
  if (status === 0 && intervalPath !== undefined) appendIntervalMark(intervalPath, 'ready');
  return status;
}

/** Waits for the color answer where one is needed, and returns the exit status. */
async function passGate(timeoutText) {
  const isTerminal = Boolean(process.stdin.isTTY && process.stdout.isTTY);
  // tmux names its version in the environment of every pane.
  if (!isColorWaitNeeded({ isTerminal, tmuxVersion: process.env.TERM_PROGRAM_VERSION })) return 0;
  process.stdin.setRawMode(true);
  process.stdin.setEncoding('utf8');
  const terminal = {
    write: (text) => process.stdout.write(text),
    onData: (listener) => process.stdin.on('data', listener),
  };
  try {
    await waitForColorAnswer(terminal, Number(timeoutText));
    return 0;
  } catch (error) {
    process.stderr.write(`\u274c color_gate.mjs: ${error.message}\n`);
    return 1;
  } finally {
    process.stdin.setRawMode(false);
    process.stdin.pause();
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main(process.argv.slice(2));
}
