/** What a faultless run of the terminal laboratory leaves behind, for tests of its checks. */

import { TEXTS } from '../../src/labs/term_lab/runs.mjs';

export const DIRECT_CONFIGURATION = Object.freeze({ terminal: 'xterm', platform: 'macos', tmux: 'none' });

const HELD_MODES = { 25: 2, 1000: 2, 1002: 1, 1003: 2, 1004: 1, 1006: 1, 1049: 1, 2004: 1 };
const SHELL_MODES = { 25: 1, 1000: 2, 1002: 2, 1003: 2, 1004: 2, 1006: 2, 1049: 2, 2004: 2 };
const HELD_STATE = {
  activeBuffer: 'alternate', isCursorHidden: true, mouseTrackingMode: 'drag',
  bracketedPasteMode: true, sendFocusMode: true,
};
const SHELL_STATE = {
  activeBuffer: 'normal', isCursorHidden: false, mouseTrackingMode: 'none',
  bracketedPasteMode: false, sendFocusMode: false,
};
const MEASURED = {
  modes: { bracketed_paste: { after_enable: 'set' } },
  kitty_keyboard: { pushed_flags: null, popped_flags: null },
};

export const FRAME_ROWS = Object.freeze(['00 term_lab frame 1', '01 é界']);

const lineSettings = (phase, isCooked) => ({
  kind: 'line_settings', phase, is_echo: isCooked, is_line_mode: isCooked, every_setting: String(isCooked),
});

/** The records from the start up to `ready`. */
export function createRecordsUntilReady() {
  return [
    lineSettings('before', true),
    { kind: 'guard', phase: 'entered', is_active: true, active_steps: ['raw-mode'], skipped_steps: [] },
    lineSettings('held', false),
    { kind: 'terminal_state', phase: 'entered', modes: HELD_MODES, keyboard_flags: null },
    { kind: 'frame', number: 1, is_repaint: false, rows: [...FRAME_ROWS] },
    { kind: 'ready' },
  ];
}

/** The records after the lab has ended, up to the line the shell would read. */
export function createRecordsAfterExit(exitCode) {
  return [
    { kind: 'child_exit', exit_code: exitCode },
    lineSettings('after', true),
    { kind: 'terminal_state', phase: 'after', modes: SHELL_MODES, keyboard_flags: null },
    { kind: 'supervised' },
  ];
}

export const LINE_AFTER_EXIT = Object.freeze({ kind: 'line_after_exit', text: TEXTS.afterExit });

/** The evidence of `run` with `records` between readiness and the end. */
export function createEvidence(run, records = []) {
  return structuredClone({
    configuration: DIRECT_CONFIGURATION,
    measured: MEASURED,
    records: [
      ...createRecordsUntilReady(), ...records, ...createRecordsAfterExit(run.exitCode), LINE_AFTER_EXIT,
    ],
    looks: {
      entered: { rows: [...FRAME_ROWS], terminalState: HELD_STATE, paneFlags: null },
      after: { rows: ['$ term_lab', run.finalText, ''], terminalState: SHELL_STATE, paneFlags: null },
    },
    exitCode: run.exitCode,
  });
}
