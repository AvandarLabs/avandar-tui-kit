import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { startBrowserBridge } from '../src/bridge_server.mjs';
import { readScreenRows } from '../src/labs/support/screen_rows.mjs';
import { createTmuxSession } from '../src/tmux_session.mjs';

const BACKGROUND_REPLY = '\x1b]11;rgb:';
// Enters the alternate screen, hides the cursor, asks for drags in SGR form and
// draws one row. Any input ends the program.
const FULL_SCREEN_SCRIPT = [
  'process.stdin.setRawMode(true);',
  'process.stdin.once("data", () => process.exit(0));',
  'process.stdout.write("\\x1b[?1049h\\x1b[?25l\\x1b[?1002h\\x1b[?1006h\\x1b[2;3Hpane row 界");',
].join(' ');

/** Resolves with everything the terminal sent once `isMatch` accepts it. */
function waitForInput(bridge, isMatch, timeoutMs = 10000) {
  return new Promise((resolve, reject) => {
    let receivedText = '';
    const failureTimer = setTimeout(() => {
      unsubscribe();
      reject(new Error(`Timed out waiting for input after ${JSON.stringify(receivedText)}`));
    }, timeoutMs);
    const unsubscribe = bridge.onTerminalInput((chunk) => {
      receivedText += chunk.toString('latin1');
      if (!isMatch(receivedText)) return;
      clearTimeout(failureTimer);
      unsubscribe();
      resolve(receivedText);
    });
  });
}

test('the bridge reports the rows, the active buffer and the cursor a program left', async () => {
  const bridge = await startBrowserBridge({ cols: 20, rows: 3 });
  try {
    await bridge.writeAndFlush('one\r\ntwo\r\nthree\r\nfour 界');
    assert.deepEqual(await bridge.getScreenRows(), ['two', 'three', 'four 界']);
    await bridge.focusTerminal();
    await bridge.page.keyboard.press('Shift+PageUp');
    await bridge.page.waitForFunction(() => window.__getActiveBufferLine(0) === 'one'
      && document.querySelector('.xterm-rows').textContent.includes('one'), null, { timeout: 5000 });
    assert.deepEqual(await bridge.getScreenRows(), ['one', 'two', 'three'], 'the rows scrolled into view');
    await bridge.page.keyboard.press('Shift+PageDown');
    await bridge.page.waitForFunction(
      () => !document.querySelector('.xterm-rows').textContent.includes('one'), null, { timeout: 5000 });
    assert.deepEqual(await bridge.getScreenRows(), ['two', 'three', 'four 界']);
    await bridge.writeAndFlush('\x1b[2;1H\x1b[2Kab  ');
    assert.equal((await bridge.getScreenRows())[1], 'ab', 'as tmux captures a row with written blanks');
    const normalState = await bridge.getTerminalState();
    assert.deepEqual([normalState.activeBuffer, normalState.isCursorHidden], ['normal', false]);

    await bridge.writeAndFlush('\x1b[?1049h\x1b[?25l\x1b[1;1Hfull');
    assert.deepEqual(await readScreenRows({ bridge, session: {}, timeoutMs: 5000 }), ['full', '', '']);
    const fullScreenState = await bridge.getTerminalState();
    assert.deepEqual([fullScreenState.activeBuffer, fullScreenState.isCursorHidden], ['alternate', true]);
  } finally {
    await bridge.close();
  }
});

test('holding the background reply lets every later reply pass first, and only that reply waits', async () => {
  const bridge = await startBrowserBridge({ cols: 20, rows: 3 });
  try {
    await bridge.holdBackgroundReply(300);
    const heldReply = waitForInput(bridge, (text) => text.includes(BACKGROUND_REPLY));
    await bridge.writeAndFlush('\x1b]11;?\x07\x1b[c');
    const receivedText = await heldReply;
    assert.ok(receivedText.indexOf('\x1b[?1;2c') >= 0, JSON.stringify(receivedText));
    assert.ok(receivedText.indexOf('\x1b[?1;2c') < receivedText.indexOf(BACKGROUND_REPLY));

    await bridge.holdBackgroundReply(0);
    const promptReply = waitForInput(bridge, (text) => text.includes('\x1b[?1;2c'));
    await bridge.writeAndFlush('\x1b]11;?\x07\x1b[c');
    assert.ok((await promptReply).startsWith(BACKGROUND_REPLY));
  } finally {
    await bridge.close();
  }
});

test('a tmux session reports the rows and the modes of its pane',
  { skip: process.platform === 'win32' }, async () => {
    const bridge = await startBrowserBridge({ cols: 40, rows: 5 });
    let session = null;
    try {
      session = await createTmuxSession({
        programPath: process.execPath,
        programArgs: ['-e', FULL_SCREEN_SCRIPT],
        tmuxMode: 'full', bridge, cols: 40, rows: 5,
      });
      await bridge.waitForScreenText('pane row');
      assert.equal((await readScreenRows({ bridge, session, timeoutMs: 5000 }))[1], '  pane row 界');
      assert.deepEqual(session.readPaneFlags(), {
        alternate_on: true, cursor_flag: false, mouse_any_flag: true,
        mouse_button_flag: true, mouse_standard_flag: false, mouse_sgr_flag: true,
      });
    } finally {
      session?.dispose();
      await bridge.close();
    }
  });

test('a pane query fails once the program and its pane are gone',
  { skip: process.platform === 'win32' }, async () => {
    const bridge = await startBrowserBridge({ cols: 40, rows: 5 });
    let session = null;
    try {
      session = await createTmuxSession({
        programPath: process.execPath,
        programArgs: ['-e', FULL_SCREEN_SCRIPT],
        tmuxMode: 'full', bridge, cols: 40, rows: 5,
      });
      await bridge.waitForScreenText('pane row');
      await bridge.pasteText('q');
      await session.waitForExit();
      assert.throws(() => session.readPaneFlags(), /found no pane/);
    } finally {
      session?.dispose();
      await bridge.close();
    }
  });

/**
 * A directory linking the only programs a session needs from `PATH`: the keeper
 * session runs `cat`.
 */
function createToolDirectory() {
  const toolDirectory = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-tools-'));
  for (const toolName of ['tmux', 'mv', 'cat']) {
    const toolPath = execFileSync('/bin/sh', ['-c', `command -v ${toolName}`], { encoding: 'utf8' }).trim();
    fs.symlinkSync(toolPath, path.join(toolDirectory, toolName));
  }
  return toolDirectory;
}

test('a pane query says why tmux could not start',
  { skip: process.platform === 'win32' }, async () => {
    const bridge = await startBrowserBridge({ cols: 40, rows: 5 });
    let toolDirectory = null;
    let tmuxLink = null;
    let tmuxPath = null;
    let session = null;
    try {
      toolDirectory = createToolDirectory();
      tmuxLink = path.join(toolDirectory, 'tmux');
      tmuxPath = fs.readlinkSync(tmuxLink);
      session = await createTmuxSession({
        programPath: process.execPath,
        programArgs: ['-e', FULL_SCREEN_SCRIPT],
        env: { ...process.env, PATH: toolDirectory },
        tmuxMode: 'full', bridge, cols: 40, rows: 5,
      });
      await bridge.waitForScreenText('pane row');
      fs.rmSync(tmuxLink);
      assert.throws(() => session.captureScreenRows(), /ENOENT/);
    } finally {
      // Disposing needs tmux again to end its private server.
      if (tmuxPath !== null && !fs.existsSync(tmuxLink)) fs.symlinkSync(tmuxPath, tmuxLink);
      session?.dispose();
      await bridge.close();
      if (toolDirectory !== null) fs.rmSync(toolDirectory, { recursive: true, force: true });
    }
  });
