/** The terminal laboratory in xterm.js, alone or with tmux in between. */

import { clickCell } from '../../cell_coords.mjs';
import { readCompleteJsonLines, waitForLogRecords, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
import { readSystemClipboard } from './system_clipboard.mjs';
import { readMeasured } from '../support/measured.mjs';
import { readScreenRows } from '../support/screen_rows.mjs';

function createActions({ bridge, session, timeoutMs }) {
  const { page } = bridge;
  return {
    press: ({ value }) => page.keyboard.press(value),
    type: ({ value }) => page.keyboard.type(value),
    paste: ({ value }) => bridge.pasteText(value),
    'hold-background': ({ value }) => bridge.holdBackgroundReply(value),
    click: async ({ value }) => (
      clickCell(page, await bridge.getTerminalState(timeoutMs), value.column, value.row)),
    blur: () => bridge.blurTerminal(),
    focus: () => bridge.focusTerminal(),
    // The emulator first and then the program's terminal, as a window does.
    resize: async ({ value }) => {
      await bridge.resizeTerminal(value.columns, value.rows);
      session.resize(value.columns, value.rows);
    },
  };
}

/** The text of the last sequence that asked the outer terminal for its clipboard. */
async function readTerminalClipboard({ bridge, timeoutMs }) {
  const { osc52Payloads } = await bridge.getTerminalState(timeoutMs);
  const payload = osc52Payloads.at(-1);
  return payload === undefined ? null : payload.decodedText ?? `unreadable: ${payload.raw}`;
}

/** What each clipboard holds, by its name in a run, or `null` for nothing. */
const CLIPBOARD_READERS = Object.freeze({
  terminal: readTerminalClipboard,
  tmux: ({ session }) => session.readTmuxBuffer(),
  system: () => readSystemClipboard(),
});

function createSession(context) {
  const { bridge, session, logPath, timeoutMs, tmuxMode } = context;
  const actions = createActions(context);
  return {
    timeoutMs,
    act: (step) => actions[step.action](step),
    readRecords: () => readCompleteJsonLines(logPath),
    waitForReady: () => waitForProbeReady(logPath, timeoutMs, session.exitPromise),
    waitForRecords: (selectValue, description) => waitForLogRecords(
      logPath, selectValue, { timeoutMs, processExitPromise: session.exitPromise, description }),
    async look() {
      const rows = await readScreenRows(context);
      // Inside tmux, xterm.js shows what tmux itself has turned on.
      return tmuxMode === null
        ? { rows, terminalState: await bridge.getTerminalState(timeoutMs), paneFlags: null }
        : {
          rows,
          terminalState: null,
          paneFlags: session.readPaneFlags(),
          tmuxVersion: session.tmuxServerInfo.version,
          isOuterPasteOn: (await bridge.getTerminalState(timeoutMs)).bracketedPasteMode,
        };
    },
    readClipboards: async (names) => Object.fromEntries(await Promise.all(
      names.map(async (name) => [name, await CLIPBOARD_READERS[name](context)]))),
    waitForExit: async () => (await session.waitForExit(timeoutMs)).exitCode,
  };
}

/**
 * Creates the driver for the configuration of `runtime`, for the laboratory's
 * scenarios in xterm.js.
 */
export function createXtermDriver(runtime) {
  const configuration = { terminal: 'xterm', ...runtime.configuration };
  return {
    configuration,
    measured: readMeasured(configuration),
    runLab: (run, useSession) => withManagedSession(
      runtime, run.args, (context) => useSession(createSession(context)), run.name),
  };
}
