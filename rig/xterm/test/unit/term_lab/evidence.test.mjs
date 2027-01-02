import assert from 'node:assert/strict';
import test from 'node:test';

import { collectEvidence, isShellState, isShown, matchesPattern } from '../../../src/labs/term_lab/evidence.mjs';
import { listRuns, listScenarios, SCENARIO_SUMMARIES, TEXTS } from '../../../src/labs/term_lab/runs.mjs';
import {
  createEvidence, createRecordsAfterExit, createRecordsUntilReady, DIRECT_CONFIGURATION, FRAME_ROWS, LINE_AFTER_EXIT,
  MEASURED,
} from '../../fixtures/term_lab_evidence.mjs';

const CONFIGURATIONS = [
  DIRECT_CONFIGURATION,
  { terminal: 'xterm', platform: 'windows', tmux: 'none' },
  { terminal: 'xterm', platform: 'linux', tmux: 'stock' },
  { terminal: 'orca', platform: 'macos', tmux: 'full' },
  { terminal: 'iterm2', platform: 'macos', tmux: 'cc-stock' },
];

/**
 * A session whose lab answers `keys` with records, and shows a frame one look
 * late.
 */
function createFakeSession(records, answers, finalLook) {
  const actions = [];
  let numLooks = 0;
  return {
    actions,
    timeoutMs: 5000,
    readRecords: () => records,
    waitForReady: async () => assert.ok(records.some((record) => record.kind === 'ready')),
    async waitForRecords(selectValue, description) {
      const found = selectValue(records);
      assert.ok(found, `nothing for ${description}`);
      return found;
    },
    async act({ action, value }) {
      actions.push(value === undefined ? [action] : [action, value]);
      records.push(...(answers[value] ?? []));
    },
    async look() {
      numLooks += 1;
      if (actions.length > 0) return finalLook;
      return { rows: numLooks === 1 ? ['$'] : [...FRAME_ROWS], terminalState: null, paneFlags: null };
    },
    waitForExit: async () => 0,
  };
}

test('every run is plain data with a name of its own', () => {
  CONFIGURATIONS.forEach((configuration) => {
    const runs = listScenarios(configuration.terminal)
      .flatMap(({ name }) => listRuns(name, configuration, MEASURED));
    assert.deepEqual(JSON.parse(JSON.stringify(runs)), runs);
    assert.equal(new Set(runs.map((run) => run.name)).size, runs.length);
    assert.ok(runs.every((run) => run.args[0] === '--supervise'));
  });
});

test('a terminal gets the scenarios that it can take part in', () => {
  const listNames = (terminal) => listScenarios(terminal).map(({ name }) => name);
  assert.deepEqual(listNames('xterm'), Object.keys(SCENARIO_SUMMARIES));
  const missingInOrca = listNames('xterm').filter((name) => !listNames('orca').includes(name));
  assert.deepEqual(missingInOrca, ['paste', 'background-late', 'clipboard-refused', 'clipboard-tools', 'resize']);
  const tools = listScenarios('xterm').find(({ name }) => name === 'clipboard-tools');
  assert.deepEqual([tools.tmux, tools.platforms], [['none'], ['linux', 'macos', 'windows']]);
});

test('Orca, which sends text only, is asked for no pointer, focus or modified key', () => {
  const configuration = { terminal: 'orca', platform: 'macos', tmux: 'none' };
  ['mouse', 'focus', 'keyboard-flags'].forEach((scenarioName) => {
    const [run] = listRuns(scenarioName, configuration);
    assert.deepEqual(run.steps.map((step) => step.value), ['entered', 'q']);
  });
});

test('a pattern matches a record that has at least its fields', () => {
  const record = { kind: 'event', event: { kind: 'Key', code: 'Enter' } };
  assert.ok(matchesPattern(record, { kind: 'event', event: { code: 'Enter' } }));
  assert.ok(!matchesPattern(record, { event: { code: 'F(2)' } }));
  assert.ok(!matchesPattern({ kind: 'event' }, { event: { code: 'Enter' } }));
});

test('a frame has to fill the screen, and a prompt has to be one of its rows', () => {
  const look = (rows) => ({ rows });
  assert.ok(isShown(look(['a ', 'b']), { frameRows: ['a', 'b'] }));
  assert.ok(!isShown(look(['a', 'b', 'c']), { frameRows: ['a', 'b'] }));
  assert.ok(!isShown(look(['a', 'c']), { frameRows: ['a', 'b'] }));
  assert.ok(isShown(look(['$ x', 'prompt', '']), { frameRows: ['prompt'] }));
  assert.ok(isShown(look(null), { text: 'anything' }), 'rows that cannot be read');
});

test('inside tmux a 3.3 shell is not ready while the outer terminal still brackets pastes', () => {
  const paneFlags = {
    alternate_on: false, cursor_flag: true, mouse_any_flag: false,
    mouse_button_flag: false, mouse_standard_flag: false, mouse_sgr_flag: false,
  };
  const look = { rows: ['$'], terminalState: null, paneFlags, tmuxVersion: 'tmux 3.3a' };
  assert.ok(!isShellState({ ...look, isOuterPasteOn: true }));
  assert.ok(isShellState({ ...look, isOuterPasteOn: false }));
});

test('tmux 3.8 keeps its outer pastes on while attached, so they are not waited for', () => {
  const paneFlags = {
    alternate_on: false, cursor_flag: true, mouse_any_flag: false,
    mouse_button_flag: false, mouse_standard_flag: false, mouse_sgr_flag: false,
  };
  const look = { rows: ['$'], terminalState: null, paneFlags, tmuxVersion: 'tmux 3.8a', isOuterPasteOn: true };
  assert.ok(isShellState(look));
  assert.ok(!isShellState({ ...look, paneFlags: { ...paneFlags, alternate_on: true } }));
});

test('a run is driven step by step, and looks again until the screen has caught up', async () => {
  const [run] = listRuns('exit-clean', DIRECT_CONFIGURATION);
  const finalLook = createEvidence(run).looks.after;
  const session = createFakeSession(
    createRecordsUntilReady(), { q: createRecordsAfterExit(0), Enter: [LINE_AFTER_EXIT] }, finalLook);
  const evidence = await collectEvidence(session, run);
  assert.deepEqual(evidence.looks.entered.rows, FRAME_ROWS);
  assert.deepEqual(evidence.looks.after, finalLook);
  assert.deepEqual(session.actions, [
    ['press', 'q'], ['paste', TEXTS.afterExit], ['click', { column: 4, row: 4 }], ['blur'], ['focus'], ['press', 'Enter'],
  ]);
});

test('a step waits for a record that comes after it, not for one from before', async () => {
  const [run] = listRuns('paste-switch', DIRECT_CONFIGURATION);
  const earlierSwitchRecord = { kind: 'terminal_state', phase: 'paste-switched' };
  const session = createFakeSession([...createRecordsUntilReady(), earlierSwitchRecord], {}, null);
  await assert.rejects(collectEvidence(session, run), /nothing for .*paste-switched.* after press "p"/);
});
