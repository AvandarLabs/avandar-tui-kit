/**
 * Local HTTP and WebSocket bridge driving browser `@xterm/xterm@6.0.0` via
 * headless Playwright Chromium for PTY session and scenario runners.
 */

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createLifecycleDiagnostics } from './log_archive.mjs';

const MODULE_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const PACKAGE_ROOT = path.resolve(MODULE_DIRECTORY, '..');

const STATIC_ROUTE_TABLE = Object.freeze({
  '/': {
    filePath: path.join(PACKAGE_ROOT, 'web', 'index.html'),
    contentType: 'text/html; charset=utf-8',
  },
  '/vendor/xterm.css': {
    filePath: path.join(PACKAGE_ROOT, 'node_modules', '@xterm', 'xterm', 'css', 'xterm.css'),
    contentType: 'text/css; charset=utf-8',
  },
  '/vendor/xterm.js': {
    filePath: path.join(PACKAGE_ROOT, 'node_modules', '@xterm', 'xterm', 'lib', 'xterm.js'),
    contentType: 'text/javascript; charset=utf-8',
  },
  '/vendor/addon-unicode11.js': {
    filePath: path.join(
      PACKAGE_ROOT,
      'node_modules',
      '@xterm',
      'addon-unicode11',
      'lib',
      'addon-unicode11.js',
    ),
    contentType: 'text/javascript; charset=utf-8',
  },
  '/src/osc52.mjs': {
    filePath: path.join(PACKAGE_ROOT, 'src', 'osc52.mjs'),
    contentType: 'text/javascript; charset=utf-8',
  },
});

function serveStaticAsset(request, response) {
  const requestUrl = new URL(request.url ?? '/', 'http://127.0.0.1');
  if (requestUrl.pathname === '/favicon.ico') {
    response.writeHead(204);
    response.end();
    return;
  }
  const routeEntry = STATIC_ROUTE_TABLE[requestUrl.pathname];
  if (!routeEntry) {
    response.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
    response.end('Not found');
    return;
  }
  const assetBytes = fs.readFileSync(routeEntry.filePath);
  response.writeHead(200, {
    'content-type': routeEntry.contentType,
    'cache-control': 'no-store',
  });
  response.end(assetBytes);
}

function listenOnEphemeralLoopbackPort(httpServer) {
  return new Promise((resolve, reject) => {
    httpServer.once('error', reject);
    httpServer.listen(0, '127.0.0.1', () => {
      const addressInfo = httpServer.address();
      resolve(typeof addressInfo === 'object' && addressInfo ? addressInfo.port : 0);
    });
  });
}

function closeHttpServer(httpServer) {
  return new Promise((resolve) => {
    if (!httpServer.listening) {
      resolve();
      return;
    }
    httpServer.closeAllConnections?.();
    httpServer.close(() => resolve());
  });
}

function chunkToBase64(chunk) {
  if (Buffer.isBuffer(chunk) || chunk instanceof Uint8Array) {
    return Buffer.from(chunk).toString('base64');
  }
  return Buffer.from(String(chunk), 'utf8').toString('base64');
}

function resolveSatisfiedAckWaiters(bridgeState) {
  [...bridgeState.ackWaiters].forEach((waiter) => {
    if (bridgeState.lastAckedSequence >= waiter.targetSequence) {
      clearTimeout(waiter.failureTimer);
      bridgeState.ackWaiters.delete(waiter);
      waiter.resolve();
    }
  });
}

function rejectAllAckWaiters(bridgeState, reasonError) {
  [...bridgeState.ackWaiters].forEach((waiter) => {
    clearTimeout(waiter.failureTimer);
    bridgeState.ackWaiters.delete(waiter);
    waiter.reject(reasonError);
  });
}

function clearPendingReadyWaiter(bridgeState, rejectionError = null) {
  const pendingWaiter = bridgeState.readyWaiter;
  if (!pendingWaiter) {
    return;
  }
  clearTimeout(pendingWaiter.failureTimer);
  bridgeState.readyWaiter = null;
  if (rejectionError) {
    pendingWaiter.reject(rejectionError);
  }
}

function handleSocketMessage(bridgeState, rawMessage) {
  const message = JSON.parse(String(rawMessage));
  if (message.type === 'terminal_ready') {
    bridgeState.isTerminalReady = true;
    bridgeState.initialTerminalState = message.state;
    const pendingWaiter = bridgeState.readyWaiter;
    clearPendingReadyWaiter(bridgeState);
    pendingWaiter?.resolve(message.state);
    return;
  }
  if (message.type === 'write_ack') {
    if (message.sequenceNumber > bridgeState.lastAckedSequence) {
      bridgeState.lastAckedSequence = message.sequenceNumber;
    }
    resolveSatisfiedAckWaiters(bridgeState);
    return;
  }
  if (message.type === 'term_input' && typeof message.data === 'string') {
    bridgeState.inputListeners.forEach((listener) => listener(message.data));
    return;
  }
  if (message.type === 'term_binary' && typeof message.binaryLatin1 === 'string') {
    const binaryBuffer = Buffer.from(message.binaryLatin1, 'latin1');
    bridgeState.inputListeners.forEach((listener) => listener(binaryBuffer));
  }
}

function waitForTerminalReadySignal(bridgeState, timeoutMs) {
  if (bridgeState.isTerminalReady) {
    return Promise.resolve(bridgeState.initialTerminalState);
  }
  clearPendingReadyWaiter(bridgeState);
  return new Promise((resolve, reject) => {
    const failureTimer = setTimeout(() => {
      bridgeState.readyWaiter = null;
      reject(new Error(`Timed out after ${timeoutMs}ms waiting for browser terminal_ready`));
    }, timeoutMs);
    bridgeState.readyWaiter = { failureTimer, resolve, reject };
  });
}

function flushPendingTerminalWrites(bridgeState, timeoutMs = 5000) {
  const targetSequence = bridgeState.lastSentSequence;
  if (bridgeState.lastAckedSequence >= targetSequence) {
    return Promise.resolve();
  }
  if (!bridgeState.isOpen || !bridgeState.activeSocket) {
    return Promise.reject(new Error('Cannot flush terminal writes: bridge socket is closed'));
  }
  return new Promise((resolve, reject) => {
    const waiter = {
      targetSequence,
      resolve,
      reject,
      failureTimer: setTimeout(() => {
        bridgeState.ackWaiters.delete(waiter);
        reject(
          new Error(
            `Timed out after ${timeoutMs}ms waiting for write_ack ${targetSequence} (last=${bridgeState.lastAckedSequence})`,
          ),
        );
      }, timeoutMs),
    };
    bridgeState.ackWaiters.add(waiter);
  });
}

function sendChunkOverBridge(bridgeState, chunk) {
  if (!bridgeState.isTerminalReady || !bridgeState.activeSocket) {
    throw new Error('Cannot write to browser terminal before terminal_ready');
  }
  bridgeState.lastSentSequence += 1;
  const sequenceNumber = bridgeState.lastSentSequence;
  bridgeState.activeSocket.send(
    JSON.stringify({
      type: 'pty_output',
      dataBase64: chunkToBase64(chunk),
      sequenceNumber,
    }),
  );
  return sequenceNumber;
}

// The packages are imported where a session starts, so a lab can be described
// without them.
async function launchChromiumPage(bridgeState, bridgeUrl, { headless, timeoutMs, executablePath }) {
  const { chromium } = await import('playwright');
  const readyPromise = waitForTerminalReadySignal(bridgeState, timeoutMs);
  readyPromise.catch(() => {});
  try {
    const launchOptions = executablePath ? { headless, executablePath } : { headless };
    bridgeState.browser = await chromium.launch(launchOptions);
    const browserContext = await bridgeState.browser.newContext({
      viewport: { width: 1280, height: 800 },
    });
    bridgeState.page = await browserContext.newPage();
    await bridgeState.page.goto(bridgeUrl);
  } catch (launchError) {
    clearPendingReadyWaiter(bridgeState);
    throw launchError;
  }
  return readyPromise;
}

async function teardownBridgeResources(bridgeState, httpServer, socketServer) {
  bridgeState.isOpen = false;
  bridgeState.isTerminalReady = false;
  clearPendingReadyWaiter(bridgeState, new Error('Bridge closed before terminal_ready'));
  rejectAllAckWaiters(bridgeState, new Error('Bridge closed before write_ack completed'));
  bridgeState.activeSocket?.close();
  bridgeState.activeSocket = null;
  socketServer.clients.forEach((clientSocket) => clientSocket.terminate());
  socketServer.close();
  if (bridgeState.browser) {
    await bridgeState.diagnostics.run('browser-close', () => bridgeState.browser.close());
    bridgeState.browser = null;
  }
  await bridgeState.diagnostics.run('http-close', () => closeHttpServer(httpServer));
}

// Plain methods only: spreading would freeze a getter's value.
function createPageMethods(bridgeState) {
  return {
    async getTerminalState(timeoutMs = 5000) {
      await flushPendingTerminalWrites(bridgeState, timeoutMs);
      return bridgeState.page.evaluate(() => window.__getTerminalState());
    },
    /**
     * Returns the text of each visible row, top to bottom, without trailing
     * blanks.
     */
    async getScreenRows(timeoutMs = 5000) {
      await flushPendingTerminalWrites(bridgeState, timeoutMs);
      const rowTexts = await bridgeState.page.evaluate(() => window.__getScreenRows());
      // Blanks a program wrote are kept by xterm.js and dropped by tmux's
      // capture-pane.
      return rowTexts.map((rowText) => rowText.replace(/ +$/, ''));
    },
    /**
     * Delays every later answer to the background color query; 0 answers at
     * once again.
     */
    holdBackgroundReply: (milliseconds) =>
      bridgeState.page.evaluate((value) => window.__holdBackgroundReply(value), milliseconds),
    /**
     * Waits until one screen row contains `expectedText`; `timeoutMs` 0 never
     * times out.
     */
    async waitForScreenText(expectedText, timeoutMs = 5000) {
      await bridgeState.page.waitForFunction(
        (text) => window.__hasScreenText(text), expectedText, { timeout: timeoutMs },
      );
    },
    clearOsc52Payloads: () => bridgeState.page.evaluate(() => window.__clearOsc52Payloads()),
    pasteText: (textToPaste) =>
      bridgeState.page.evaluate((value) => window.__pasteText(value), textToPaste),
    blurTerminal: () => bridgeState.page.evaluate(() => window.__blurTerminal()),
    focusTerminal: () => bridgeState.page.evaluate(() => window.__focusTerminal()),
    resizeTerminal: (cols, rows) => bridgeState.page.evaluate(
      (size) => window.__resizeTerminal(size.cols, size.rows), { cols, rows }),
  };
}

function createBridgeController(bridgeState, httpServer, socketServer, port, cols, rows) {
  const bridgeUrl = `http://127.0.0.1:${port}/?cols=${cols}&rows=${rows}`;
  return {
    port,
    url: bridgeUrl,
    get isTerminalReady() {
      return bridgeState.isTerminalReady;
    },
    get isOpen() {
      return bridgeState.isOpen && bridgeState.activeSocket !== null;
    },
    get initialTerminalState() {
      return bridgeState.initialTerminalState;
    },
    get page() {
      return bridgeState.page;
    },
    openBrowser: ({ headless = true, timeoutMs = 15000, executablePath } = {}) =>
      launchChromiumPage(bridgeState, bridgeUrl, { headless, timeoutMs, executablePath }),
    writeToTerminal: (chunk) => sendChunkOverBridge(bridgeState, chunk),
    flushTerminalWrites: (timeoutMs = 5000) => flushPendingTerminalWrites(bridgeState, timeoutMs),
    async writeAndFlush(chunk, timeoutMs = 5000) {
      sendChunkOverBridge(bridgeState, chunk);
      await flushPendingTerminalWrites(bridgeState, timeoutMs);
    },
    onTerminalInput(listener) {
      bridgeState.inputListeners.add(listener);
      return () => bridgeState.inputListeners.delete(listener);
    },
    ...createPageMethods(bridgeState),
    close: () => teardownBridgeResources(bridgeState, httpServer, socketServer),
  };
}

/**
 * Starts the local HTTP and WebSocket bridge server on `127.0.0.1:0` without
 * launching Chromium, returning a bridge controller for tests and `startBrowserBridge`.
 */
export async function createBridgeServer({ cols = 100, rows = 30, diagnostics = createLifecycleDiagnostics({ env: {} }) } = {}) {
  const { WebSocketServer } = await import('ws');
  const httpServer = http.createServer(serveStaticAsset);
  const socketServer = new WebSocketServer({ server: httpServer, path: '/bridge' });
  const bridgeState = {
    diagnostics,
    isOpen: true,
    isTerminalReady: false,
    initialTerminalState: null,
    activeSocket: null,
    browser: null,
    page: null,
    readyWaiter: null,
    lastSentSequence: 0,
    lastAckedSequence: 0,
    ackWaiters: new Set(),
    inputListeners: new Set(),
  };

  socketServer.on('connection', (socket) => {
    bridgeState.activeSocket = socket;
    socket.on('message', (rawData) => handleSocketMessage(bridgeState, rawData));
    socket.on('close', () => {
      if (bridgeState.activeSocket === socket) {
        bridgeState.activeSocket = null;
        rejectAllAckWaiters(
          bridgeState,
          new Error('Browser terminal WebSocket closed unexpectedly.'),
        );
      }
    });
  });

  const port = await listenOnEphemeralLoopbackPort(httpServer);
  return createBridgeController(bridgeState, httpServer, socketServer, port, cols, rows);
}

/**
 * Starts the local HTTP/WebSocket bridge, launches headless Playwright Chromium,
 * and resolves the ready bridge controller once `@xterm/xterm@6.0.0` reports
 * `terminal_ready` with measured cell dimensions (closing all handles on error).
 */
export async function startBrowserBridge({
  cols = 100,
  rows = 30,
  headless = true,
  timeoutMs = 15000,
  executablePath,
  diagnostics,
} = {}) {
  const bridge = await createBridgeServer({ cols, rows, diagnostics });
  try {
    await bridge.openBrowser({ headless, timeoutMs, executablePath });
    return bridge;
  } catch (launchError) {
    await bridge.close();
    throw launchError;
  }
}
