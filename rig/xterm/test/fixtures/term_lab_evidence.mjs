/**
 * What a faultless run of the terminal laboratory leaves behind, for tests of
 * its checks.
 */

import { TEXTS } from '../../src/labs/term_lab/runs.mjs';

/** xterm.js on macOS without tmux, which the evidence here comes from. */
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
export const MEASURED = {
  modes: { bracketed_paste: { after_enable: 'set' } },
  kitty_keyboard: { pushed_flags: null, popped_flags: null },
  background_color: { answered: true, is_dark: true },
};

/** The rows of the first frame, on the screen at the first look. */
export const FRAME_ROWS = Object.freeze(['00 term_lab frame 1', '01 é界']);

const createLineSettingsRecord = (phase, isCooked) => ({
  kind: 'line_settings', phase, is_echo: isCooked, is_line_mode: isCooked, every_setting: String(isCooked),
});

/** The records from the start up to `ready`. */
export function createRecordsUntilReady() {
  return [
    createLineSettingsRecord('before', true),
    { kind: 'guard', phase: 'entered', is_active: true, active_steps: ['raw-mode'], skipped_steps: [] },
    createLineSettingsRecord('held', false),
    { kind: 'terminal_state', phase: 'entered', modes: HELD_MODES, keyboard_flags: null },
    { kind: 'frame', number: 1, is_repaint: false, rows: [...FRAME_ROWS] },
    { kind: 'ready' },
  ];
}

/** The records after the lab has ended, up to the line the shell would read. */
export function createRecordsAfterExit(exitCode) {
  return [
    { kind: 'child_exit', exit_code: exitCode },
    createLineSettingsRecord('after', true),
    { kind: 'terminal_state', phase: 'after', modes: SHELL_MODES, keyboard_flags: null },
    { kind: 'supervised' },
  ];
}

/** What the lab logs for the line typed after it has ended. */
export const LINE_AFTER_EXIT = Object.freeze({ kind: 'line_after_exit', text: TEXTS.afterExit });

/** The evidence of `run` with `records` between readiness and the end. */
export function createEvidence(run, records = []) {
  const step = run.steps.find(({ value }) => value === 'drained' || value === 'copied');
  const inputLooks = {};
  if (step && records.some(({ kind }) => kind === 'drained' || kind === 'clipboard')) {
    const code = step.drawn_for.last_event;
    const rows = ['00 term_lab frame 2', `01  last event: ${code} é界`];
    const keyIndex = records.findIndex((entry) => entry.event?.code === code && entry.event.key_kind === 'Press');
    records = [...records];
    if (keyIndex < 0) records.unshift({ kind: 'event', event: { kind: 'Key', key_kind: 'Press', code } });
    const quit = records.findIndex((entry) => entry.event?.code === "Char('q')");
    records.splice(quit < 0 ? records.length : quit, 0, { kind: 'frame', number: 2, is_repaint: false, rows });
    inputLooks[step.value] = { rows, terminalState: HELD_STATE, paneFlags: null };
  }
  const resizeIndex = records.findIndex((entry) => entry.event?.kind === 'Resize');
  if (resizeIndex >= 0) {
    const rows = ['00 term_lab frame 2', '01  last event: not a key é界'];
    records = records.toSpliced(resizeIndex + 1, 0, { kind: 'frame', number: 2, is_repaint: true, rows });
    inputLooks.resized = { rows, terminalState: HELD_STATE, paneFlags: null };
  }
  return structuredClone({
    configuration: DIRECT_CONFIGURATION,
    measured: MEASURED,
    records: [
      ...createRecordsUntilReady(), ...records, ...createRecordsAfterExit(run.exitCode), LINE_AFTER_EXIT,
    ],
    looks: {
      ...inputLooks,
      entered: { rows: [...FRAME_ROWS], terminalState: HELD_STATE, paneFlags: null },
      after: { rows: ['$ term_lab', run.finalText, ''], terminalState: SHELL_STATE, paneFlags: null },
    },
    exitCode: run.exitCode,
  });
}

/** What a panic on a background thread leaves in the log. */
export const BACKGROUND_PANIC_RECORDS = Object.freeze([
  { kind: 'output', writer: 'frame', text: 'half \x1b[' },
  { kind: 'hook', thread: 'worker', message: TEXTS.backgroundPanic, is_guard_active: true },
  { kind: 'background_panic', thread: 'worker', message: TEXTS.backgroundPanic, location: 'interface.rs:1:1' },
]);

/** The first record of a kind, and of a phase when one is named. */
export function findKind(evidence, kind, phase) {
  return evidence.records.find(
    (record) => record.kind === kind && (phase === undefined || record.phase === phase));
}
