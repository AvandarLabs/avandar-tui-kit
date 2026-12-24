import assert from 'node:assert/strict';
import test from 'node:test';

import { WebSocket } from 'ws';
import { createBridgeServer, startBrowserBridge } from '../../src/bridge_server.mjs';
import { startPtySession } from '../../src/pty_session.mjs';
import { SAMPLE_TERMINAL_STATE } from '../fixtures/sample_terminal_state.mjs';
import { countActiveTimers } from './active_timers.mjs';

function waitForTerminalInputMatching(bridge, isMatch, timeoutMs = 5000) {
  return new Promise((resolve, reject) => {
    let accumulatedInput = '';
    const unsubscribe = bridge.onTerminalInput((inputChunk) => {
      accumulatedInput += Buffer.isBuffer(inputChunk)
        ? inputChunk.toString('latin1')
        : String(inputChunk);
      if (isMatch(accumulatedInput)) {
        clearTimeout(failureTimer);
        unsubscribe();
        resolve(accumulatedInput);
      }
    });
    const failureTimer = setTimeout(() => {
      unsubscribe();
      reject(new Error(`Timed out after ${timeoutMs}ms waiting for terminal input`));
    }, timeoutMs);
  });
}

function waitForBinaryInputBuffer(bridge, expectedLength, timeoutMs = 5000) {
  return new Promise((resolve, reject) => {
    const receivedChunks = [];
    let totalBytes = 0;
    const unsubscribe = bridge.onTerminalInput((inputChunk) => {
      receivedChunks.push(inputChunk);
      totalBytes += Buffer.isBuffer(inputChunk) ? inputChunk.length : Buffer.byteLength(inputChunk);
      if (totalBytes >= expectedLength) {
        clearTimeout(failureTimer);
        unsubscribe();
        resolve(receivedChunks);
      }
    });
    const failureTimer = setTimeout(() => {
      unsubscribe();
      reject(new Error(`Timed out after ${timeoutMs}ms waiting for binary terminal input`));
    }, timeoutMs);
  });
}

test('startBrowserBridge clears its ready timeout handle when Chromium launch fails', async () => {
  const baselineTimerCount = countActiveTimers();
  await assert.rejects(
    () =>
      startBrowserBridge({
        cols: 100,
        rows: 30,
        timeoutMs: 60000,
        executablePath: '/nonexistent-chromium-binary-rig-xterm-test',
      }),
    /executable doesn't exist|Failed to launch|ENOENT/i,
  );
  assert.equal(countActiveTimers(), baselineTimerCount);
});

test('browser bridge loads xterm.js 6.0.0 + Unicode11, preserves binary >= 0x80, and captures OSC 52', async () => {
  const bridge = await startBrowserBridge({ cols: 100, rows: 30 });
  try {
    const initial = bridge.initialTerminalState;
    assert.equal(initial.unicodeVersion, '11');
    assert.ok(initial.cellWidthPx > 0 && initial.cellHeightPx > 0);

    const queryReplyPromise = waitForTerminalInputMatching(
      bridge,
      (inputText) => inputText.includes('\x1b[?1002;1$y') && inputText.includes('\x1b[?1;2c'),
    );
    await bridge.writeAndFlush(
      '\x1b[?1000h\x1b[?1002h\x1b[?1006h\x1b[?2004h\x1b[?1004h\x1b]52;c;aGVsbG8=\x07\x1b]11;?\x07\x1b[?1002$p\x1b[c',
    );
    assert.match(await queryReplyPromise, /rgb:1212\/2727\/3838/);

    const activeState = await bridge.getTerminalState();
    assert.equal(activeState.mouseTrackingMode, 'drag');
    assert.equal(activeState.osc52Payloads[0].decodedText, 'hello');

    await bridge.writeAndFlush('\x1b[?1006l\x1b[?1002l\x1b[?1000h');
    const binaryChunksPromise = waitForBinaryInputBuffer(bridge, 12);
    await bridge.page.mouse.click(
      initial.screenLeftPx + 97.5 * initial.cellWidthPx,
      initial.screenTopPx + 5.5 * initial.cellHeightPx,
    );
    const binaryChunks = await binaryChunksPromise;
    assert.ok(Buffer.isBuffer(binaryChunks[0]));
    const combinedBinary = Buffer.concat(binaryChunks);
    assert.equal(combinedBinary.length, 12);
    assert.equal(combinedBinary[4], 0x82);
  } finally {
    await bridge.close();
  }
});

test(
  'startPtySession round-trips binary bytes >= 0x80 and Unicode11 CPR width without UTF-8 expansion',
  { skip: process.platform === 'win32' },
  async () => {
    const bridge = await startBrowserBridge({ cols: 100, rows: 30 });
    try {
      const childScript = [
        'process.stdin.setRawMode(true);',
        'const chunks = [];',
        'process.stdin.on("data", (chunk) => {',
        '  chunks.push(chunk);',
        '  const buf = Buffer.concat(chunks);',
        '  if (buf.includes(Buffer.from([0x1b, 0x5b, 0x4d, 0x20, 0x82, 0x26]))) process.exit(0);',
        '});',
        'process.stdout.write("\\x1b[?1000h\\x1b[1;1H\ud83e\udd80\\x1b[6n");',
      ].join(' ');

      const cprReplyPromise = waitForTerminalInputMatching(bridge, (text) => text.includes('\x1b[1;3R'));
      const ptySession = startPtySession({ command: process.execPath, args: ['-e', childScript], bridge });
      try {
        await cprReplyPromise;
        const initial = bridge.initialTerminalState;
        await bridge.page.mouse.click(
          initial.screenLeftPx + 97.5 * initial.cellWidthPx,
          initial.screenTopPx + 5.5 * initial.cellHeightPx,
        );
        const exitOutcome = await ptySession.waitForExit(5000);
        assert.equal(exitOutcome.exitCode, 0);
      } finally {
        ptySession.dispose();
      }
    } finally {
      await bridge.close();
    }
  },
);

test('startBrowserBridge blurTerminal and focusTerminal toggle active xterm helper focus', async () => {
  const bridge = await startBrowserBridge({ cols: 100, rows: 30 });
  try {
    await bridge.writeAndFlush('\x1b[?1004h');
    await bridge.blurTerminal();
    const blurredActiveTag = await bridge.page.evaluate(() => document.activeElement?.className ?? '');
    assert.equal(blurredActiveTag, '');
    await bridge.focusTerminal();
    const focusedActiveTag = await bridge.page.evaluate(() => document.activeElement?.className ?? '');
    assert.match(focusedActiveTag, /xterm-helper-textarea/);
  } finally {
    await bridge.close();
  }
});

test('flushTerminalWrites rejects immediately when the browser WebSocket closes mid-write', async () => {
  const rawBridge = await createBridgeServer({ cols: 100, rows: 30 });
  try {
    const mockSocket = new WebSocket(`ws://127.0.0.1:${rawBridge.port}/bridge`);
    await new Promise((resolve) => mockSocket.once('open', resolve));
    mockSocket.send(JSON.stringify({ type: 'terminal_ready', state: SAMPLE_TERMINAL_STATE }));
    const pongReceived = new Promise((resolve) => mockSocket.once('pong', resolve));
    mockSocket.ping();
    await pongReceived;
    rawBridge.writeToTerminal('unacknowledged-output');
    const pendingFlush = rawBridge.flushTerminalWrites(5000);
    mockSocket.close();
    await assert.rejects(pendingFlush, /Browser terminal WebSocket closed unexpectedly/);
  } finally {
    await rawBridge.close();
  }
});

test('bridge waitForScreenText resolves for text written before or after the wait starts', async () => {
  const bridge = await startBrowserBridge({ cols: 40, rows: 5 });
  try {
    await bridge.writeAndFlush('already visible');
    await bridge.waitForScreenText('already visible');

    const laterText = bridge.waitForScreenText('RIG-LATER');
    // Cursor movement splits the bytes, so only the rendered row holds the whole text.
    bridge.writeToTerminal('\r\nRIG-\x1b[1;1H\x1b[2;5HLATER');
    await laterText;

    await assert.rejects(() => bridge.waitForScreenText('never written', 50), /Timeout 50ms/);
  } finally {
    await bridge.close();
  }
});
