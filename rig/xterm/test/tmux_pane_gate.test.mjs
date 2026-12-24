/**
 * Proves the tmux pane gate with a stalled Node process: whatever a pane
 * program forwards reaches xterm.js even when Node neither reads nor writes the
 * outer PTY from the moment the pane is released until its program has finished.
 */

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import test from 'node:test';

import { startBrowserBridge } from '../src/bridge_server.mjs';
import { createLifecycleDiagnostics } from '../src/log_archive.mjs';
import { PANE_FINISHED_MARKER } from '../src/tmux_pane_gate.mjs';
import { createTmuxSession } from '../src/tmux_session.mjs';

const SKIP_ON_WIN32 = { skip: process.platform === 'win32' };

/**
 * Prints fenced lines before `emission`, so tmux handles each one in its own
 * event loop pass and has output waiting for the stalled outer terminal.
 */
const FENCED_WRITER_SCRIPT = [
  'const fs = require("node:fs");',
  'require("node:child_process").spawnSync("stty", ["raw", "-echo"], { stdio: "inherit" });',
  'const reply = Buffer.alloc(64);',
  'for (let line = 0; line < 20; line += 1) {',
  '  fs.writeSync(1, `\\r\\x1b[2Kfenced line ${line}\\x1b[6n`);',
  '  fs.readSync(0, reply);',
  '}',
  'fs.writeSync(1, Buffer.from(process.argv[1], "base64"));',
].join('\n');

function buildOsc52Emission(form, token) {
  const plainSequence = `\x1b]52;c;${Buffer.from(token).toString('base64')}\x07`;
  return form === 'plain'
    ? plainSequence
    : `\x1bPtmux;${plainSequence.replaceAll('\x1b', '\x1b\x1b')}\x1b\\`;
}

function stallNodeUntilProgramFinished(socketName) {
  const deadline = Date.now() + 15000;
  for (;;) {
    const capturedPane = spawnSync('tmux', ['-L', socketName, 'capture-pane', '-p', '-t', 'probe'], {
      encoding: 'utf8',
    });
    if (capturedPane.status !== 0 || capturedPane.stdout.includes(PANE_FINISHED_MARKER)) {
      return;
    }
    assert.ok(Date.now() < deadline, `pane program never finished:\n${capturedPane.stdout}`);
  }
}

function createStallingDiagnostics() {
  const diagnostics = {
    ...createLifecycleDiagnostics({ env: {} }),
    withLabels: () => diagnostics,
    record(boundary, phase, details) {
      if (boundary === 'pane-release' && phase === 'return') {
        stallNodeUntilProgramFinished(details.socketName);
      }
    },
  };
  return diagnostics;
}

for (const [form, expectedBuffer] of [['plain', 'gate-plain'], ['tmux', null]]) {
  test(`createTmuxSession delivers ${form} OSC 52 while Node stalls from pane release to program exit`, SKIP_ON_WIN32, async () => {
    const token = `gate-${form}`;
    const emission = Buffer.from(buildOsc52Emission(form, token)).toString('base64');
    const bridge = await startBrowserBridge({ cols: 100, rows: 30 });
    let session = null;
    try {
      session = await createTmuxSession({
        programPath: process.execPath,
        programArgs: ['-e', FENCED_WRITER_SCRIPT, emission],
        tmuxMode: 'full',
        bridge,
        diagnostics: createStallingDiagnostics(),
      });
      const exitOutcome = await session.waitForExit(10000);
      const terminalState = await bridge.getTerminalState();
      assert.equal(exitOutcome.exitCode, 0);
      assert.equal(session.readTmuxBuffer(), expectedBuffer);
      assert.deepEqual(terminalState.osc52Payloads.map((payload) => payload.decodedText), [token]);
    } finally {
      session?.dispose();
      await bridge.close();
    }
  });
}
