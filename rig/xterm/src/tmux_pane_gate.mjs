/**
 * Gate around a tmux pane program: it starts only once tmux has settled after
 * the client attached, and its pane closes only once xterm.js has everything.
 *
 * Both ends matter for what a pane forwards to the outer terminal (`OSC 52`
 * and `DCS tmux;` passthrough). tmux drops a forward, without queueing it,
 * while a full client redraw is pending, and an attaching client causes several:
 * tmux 3.8 schedules one for each device and `?2026` reply it parses. When its
 * client exits, tmux also discards output it has not written yet.
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

import { isTmux33Version } from './interactive_scenario.mjs';

const PANE_SETTLED_MARKER = 'RIG-PANE-SETTLED';
const PANE_RELEASE_CHANNEL = '__rig_pane_release';
const PANE_EXIT_CHANNEL = '__rig_pane_exit';

/** Text the pane shows after its program finished, while it waits to close. */
export const PANE_FINISHED_MARKER = 'RIG-PANE-FINISHED';

/**
 * Writes the shell wrapper that runs the pane program between the two gates
 * and records its exit status, returning the wrapper and status file paths.
 */
export function writePaneWrapperScript(scratchDir) {
  const wrapperPath = path.join(scratchDir, 'run-pane.sh');
  const paneExitTemporaryPath = path.join(scratchDir, 'pane.exit.tmp');
  const paneExitPath = path.join(scratchDir, 'pane.exit');
  const scriptLines = [
    '#!/bin/sh',
    'tmux_socket=$1; pane_exit_tmp=$2; pane_exit_file=$3; shift 3',
    '# The harness types Enter behind the attach replies, so tmux has parsed them all.',
    'read -r _attach_fence',
    '# tmux shows this only when no redraw is pending.',
    `printf '%s' '${PANE_SETTLED_MARKER}'`,
    `tmux -L "$tmux_socket" wait-for ${PANE_RELEASE_CHANNEL}`,
    '# Hand the program the blank screen and home cursor of a new pane.',
    "printf '\\r\\033[2K\\033[H'",
    '"$@"; pane_status=$?',
    'printf "%s\\n" "$pane_status" > "$pane_exit_tmp"',
    'mv "$pane_exit_tmp" "$pane_exit_file"',
    '# This follows all program output, so once it is visible nothing is left to lose.',
    `printf '\\r\\n%s' '${PANE_FINISHED_MARKER}'`,
    `tmux -L "$tmux_socket" wait-for ${PANE_EXIT_CHANNEL}`,
    'exit "$pane_status"',
    '',
  ];
  fs.writeFileSync(wrapperPath, scriptLines.join('\n'), { encoding: 'utf8', mode: 0o755 });
  fs.chmodSync(wrapperPath, 0o755);
  return { wrapperPath, paneExitTemporaryPath, paneExitPath };
}

function signalTmuxChannel(channelName, { socketName, sanitizedEnv }) {
  spawnSync('tmux', ['-L', socketName, 'wait-for', '-S', channelName], {
    env: sanitizedEnv,
    stdio: 'ignore',
  });
}

/**
 * Starts listening for the outer terminal's last reply to a tmux client attach,
 * returning `{ replyPromise, cleanup }`.
 */
export function createAttachReplyWaiter(bridge, tmuxVersion, timeoutMs) {
  const expectedReplyPrefix = isTmux33Version(tmuxVersion) ? '\x1b[>' : '\x1b]11;rgb:';
  let accumulatedInput = '';
  let resolveReply = null;
  let rejectReply = null;
  const replyPromise = new Promise((resolve, reject) => {
    resolveReply = resolve;
    rejectReply = reject;
  });
  const timer = setTimeout(() => {
    cleanup();
    rejectReply(new Error(`Timed out after ${timeoutMs}ms waiting for tmux client handshake`));
  }, timeoutMs);
  const unsubscribe = bridge.onTerminalInput((chunk) => {
    accumulatedInput += chunk;
    if (accumulatedInput.includes(expectedReplyPrefix)) {
      cleanup();
      resolveReply();
    }
  });
  function cleanup() {
    clearTimeout(timer);
    unsubscribe();
  }
  return { replyPromise, cleanup };
}

/**
 * Releases the pane program once tmux has parsed every attach reply and has no
 * redraw pending, rejecting if the client exits or `timeoutMs` passes first.
 */
export async function releaseSettledPane({
  bridge, ptySession, attachReplyWaiter, socketName, sanitizedEnv, timeoutMs, diagnostics,
}) {
  const unexpectedExit = ptySession.exitPromise.then(({ exitCode }) => {
    throw new Error(`tmux client exited (${exitCode}) before the pane was released`);
  });
  try {
    await Promise.race([attachReplyWaiter.replyPromise, unexpectedExit]);
    ptySession.write('\r');
    await Promise.race([
      bridge.waitForScreenText(PANE_SETTLED_MARKER, timeoutMs),
      unexpectedExit,
    ]);
    signalTmuxChannel(PANE_RELEASE_CHANNEL, { socketName, sanitizedEnv });
    diagnostics?.record('pane-release', 'return', { socketName });
  } finally {
    attachReplyWaiter.cleanup();
  }
}

/**
 * Lets the pane close as soon as xterm.js shows that its program finished. A
 * session torn down earlier never shows it, and needs no signal.
 */
export async function closePaneWhenDrained({ bridge, socketName, sanitizedEnv, diagnostics }) {
  try {
    await bridge.waitForScreenText(PANE_FINISHED_MARKER, 0);
  } catch {
    return;
  }
  signalTmuxChannel(PANE_EXIT_CHANNEL, { socketName, sanitizedEnv });
  diagnostics?.record('pane-drained', 'return', { socketName });
}
