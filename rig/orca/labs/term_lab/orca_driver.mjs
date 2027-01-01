/** The terminal laboratory in live Orca, alone or with tmux in between. */

import { createConfiguration } from '../../../xterm/src/lab_registry.mjs';
import { readMeasured } from '../../../xterm/src/labs/support/measured.mjs';
import { withOrcaSession } from '../support/terminal_session.mjs';

const KEY_BYTES = Object.freeze({ Enter: '\r', F2: '\x1bOQ', Escape: '\x1b', 'Control+q': '\x11' });

function createActions(session) {
  return {
    press: ({ value }) => session.send(KEY_BYTES[value] ?? value),
    type: ({ value }) => session.send(value),
    // Typed and not pasted. The modes are asked for, and nothing here can
    // paste.
    paste: ({ value }) => session.send(value),
    // Orca's command line has no pointer and cannot take the focus away.
    click: async () => {},
    blur: async () => {},
    focus: async () => {},
    // Orca answers when it likes, so live Orca only checks that keys typed
    // after a question arrive in order.
    'hold-background': async () => {},
  };
}

/**
 * What a read says while the background terminal or its tmux server is
 * starting.
 */
const NOT_THERE_YET = /no rendered screen|capture-pane/;

/**
 * A run with no `ready` record is first looked at after `supervised`. While a
 * read finds no screen, nothing is seen, so the caller looks again.
 */
async function readRowsSeen(session) {
  try {
    return await session.getScreenRows();
  } catch (error) {
    if (NOT_THERE_YET.test(error.message)) return [];
    throw error;
  }
}

function createSession(session, timeoutMs) {
  const actions = createActions(session);
  return {
    ...session,
    timeoutMs,
    act: (step) => actions[step.action](step),
    // A run in Orca names none: nothing there can be read.
    readClipboards: async () => ({}),
    look: async () => ({ rows: await readRowsSeen(session), terminalState: null, paneFlags: null }),
  };
}

/**
 * Creates the driver for the configuration of `runtime`, for the laboratory's
 * scenarios in Orca.
 */
export function createOrcaTermDriver(runtime) {
  const configuration = { terminal: 'orca', ...createConfiguration(runtime.tmuxMode) };
  return {
    configuration,
    measured: readMeasured(configuration),
    // A person's extra arguments come first, so that a run can still be varied.
    runLab: (run, useSession) => withOrcaSession(
      runtime, [...runtime.programArgs, ...run.args],
      (session) => useSession(createSession(session, runtime.timeoutMs))),
  };
}
