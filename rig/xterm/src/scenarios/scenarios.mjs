/**
 * Scenario coordinator (`batch`, `osc52`, `interactive`, `panic`, `all`, and
 * `passthrough`) shared by direct xterm.js and private-socket tmux runs.
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { MOUSE_SCENARIOS } from '../args.mjs';
import { runMouseScenario } from '../mouse_scenarios.mjs';
import {
  executeInteractiveScenario,
  shouldExpectOuterMouseEvents,
  waitForReadyOuterTerminalModes,
} from '../interactive_scenario.mjs';
import { startPtySession } from '../pty_session.mjs';
import { readJsonLines, waitForProbeReady } from '../ready_waiter.mjs';
import { withManagedSession } from './managed_session.mjs';

function createDefaultPtySession({ programPath, programArgs, cols, rows, bridge, diagnostics }) {
  return startPtySession({
    command: programPath,
    args: programArgs,
    cols,
    rows,
    bridge,
    diagnostics,
  });
}

function normalizeScenarioRuntime(runtime) {
  return {
    diagnostics: runtime.diagnostics,
    createBridge: runtime.createBridge,
    program: runtime.program ?? path.basename(runtime.programPath),
    programPath: runtime.programPath,
    extraArgs: runtime.extraArgs ?? [],
    timeoutMs: runtime.timeoutMs ?? 20000,
    createSession: runtime.createSession ?? createDefaultPtySession,
    tmuxMode: runtime.tmuxMode ?? null,
    readTmuxBuffer: runtime.readTmuxBuffer ?? null,
  };
}

async function executeBatchScenario(runtime) {
  return withManagedSession(
    runtime,
    ['--batch'],
    async (sessionContext) => {
      await waitForProbeReady(
        sessionContext.logPath,
        sessionContext.timeoutMs,
        sessionContext.session.exitPromise,
      );
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(exitOutcome.exitCode, 0, `batch probe exited with ${exitOutcome.exitCode}`);

      const terminalStateAfterExit = await sessionContext.bridge.getTerminalState(
        sessionContext.timeoutMs,
      );
      assert.equal(terminalStateAfterExit.unicodeVersion, '11');
      assert.equal(terminalStateAfterExit.mouseTrackingMode, 'none');

      const records = readJsonLines(sessionContext.logPath);
      return {
        scenario: 'batch',
        exitCode: exitOutcome.exitCode,
        terminalStateAfterExit,
        records,
      };
    },
    'batch',
  );
}

async function readActiveTmuxBuffer(runtime, session) {
  if (runtime.tmuxMode === null) {
    return null;
  }
  if (typeof session.readTmuxBuffer === 'function') {
    return session.readTmuxBuffer();
  }
  return typeof runtime.readTmuxBuffer === 'function' ? runtime.readTmuxBuffer(session) : null;
}

async function runSingleOsc52Probe(runtime, form, token) {
  const managedOsc52Args = ['--batch', '--osc52', token, '--osc52-form', form];
  return withManagedSession(
    runtime,
    managedOsc52Args,
    async (sessionContext) => {
      await waitForProbeReady(
        sessionContext.logPath,
        sessionContext.timeoutMs,
        sessionContext.session.exitPromise,
      );
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(exitOutcome.exitCode, 0, `osc52 (${form}) exited with ${exitOutcome.exitCode}`);

      const terminalState = await sessionContext.bridge.getTerminalState(sessionContext.timeoutMs);
      const tmuxBuffer = await readActiveTmuxBuffer(runtime, sessionContext.session);
      if (runtime.tmuxMode === null) {
        assert.ok(
          terminalState.osc52Payloads.some((payload) => payload.decodedText === token),
          `expected xterm.js OSC 52 payload '${token}' in direct xterm.js run`,
        );
      }
      return { form, token, osc52Payloads: terminalState.osc52Payloads, tmuxBuffer };
    },
    `osc52-${form}`,
  );
}

async function executeOsc52Scenario(runtime) {
  const probeConfigs =
    runtime.tmuxMode === null
      ? [{ form: 'plain', token: 'tuikit-xterm-osc52-plain' }]
      : [
          { form: 'plain', token: 'tuikit-tmux-osc52-plain' },
          { form: 'tmux', token: 'tuikit-tmux-osc52-wrapped' },
          { form: 'both', token: 'tuikit-tmux-osc52-both' },
        ];
  const probes = [];
  for (const probeConfig of probeConfigs) {
    probes.push(await runSingleOsc52Probe(runtime, probeConfig.form, probeConfig.token));
  }
  return { scenario: 'osc52', probes };
}

async function runPanicInSession(sessionContext) {
  await waitForProbeReady(
    sessionContext.logPath,
    sessionContext.timeoutMs,
    sessionContext.session.exitPromise,
  );
  await waitForReadyOuterTerminalModes(sessionContext);
  const terminalStateBeforePanic = await sessionContext.bridge.getTerminalState(
    sessionContext.timeoutMs,
  );
  if (shouldExpectOuterMouseEvents(sessionContext)) {
    assert.notEqual(
      terminalStateBeforePanic.mouseTrackingMode,
      'none',
      'expected active mouse tracking before triggering F12 panic',
    );
  }

  await sessionContext.bridge.page.keyboard.press('F12');
  const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
  assert.ok(
    exitOutcome.exitCode !== 0 || exitOutcome.signal !== 0,
    'expected non-zero exit status when F12 panic triggers',
  );

  const terminalStateAfterPanic = await sessionContext.bridge.getTerminalState(
    sessionContext.timeoutMs,
  );
  assert.equal(terminalStateAfterPanic.mouseTrackingMode, 'none');
  assert.equal(terminalStateAfterPanic.bracketedPasteMode, false);
  // Windows ConPTY owns outer DECSET 1004 (`?1004h`) until `ClosePseudoConsole` (`dispose()`).
  assert.equal(terminalStateAfterPanic.sendFocusMode, process.platform === 'win32');

  return {
    scenario: 'panic',
    exitCode: exitOutcome.exitCode,
    signal: exitOutcome.signal,
    terminalStateBeforePanic,
    terminalStateAfterPanic,
  };
}

async function executePanicScenario(runtime) {
  return withManagedSession(runtime, [], runPanicInSession, 'panic');
}

async function executePassthroughScenario(runtime) {
  return withManagedSession(
    runtime,
    [],
    async (sessionContext) => {
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(
        exitOutcome.exitCode,
        0,
        `passthrough program exited with ${exitOutcome.exitCode}`,
      );
      const records = fs.existsSync(sessionContext.logPath)
        ? readJsonLines(sessionContext.logPath)
        : [];
      return { scenario: 'passthrough', exitCode: exitOutcome.exitCode, records };
    },
    'passthrough',
  );
}

async function dispatchScenarioByName(scenarioName, runtime) {
  if (MOUSE_SCENARIOS.includes(scenarioName)) {
    return runMouseScenario(runtime, scenarioName);
  }
  if (scenarioName === 'batch') {
    return executeBatchScenario(runtime);
  }
  if (scenarioName === 'osc52') {
    return executeOsc52Scenario(runtime);
  }
  if (scenarioName === 'interactive') {
    return executeInteractiveScenario(runtime, withManagedSession);
  }
  if (scenarioName === 'panic') {
    return executePanicScenario(runtime);
  }
  if (scenarioName === 'passthrough') {
    return executePassthroughScenario(runtime);
  }
  if (scenarioName === 'all') {
    const batch = await executeBatchScenario(runtime);
    const osc52 = await executeOsc52Scenario(runtime);
    const interactive = await executeInteractiveScenario(runtime, withManagedSession);
    const panic = await executePanicScenario(runtime);
    return { scenario: 'all', batch, osc52, interactive, panic };
  }
  throw new Error(`Unsupported scenario '${scenarioName}'.`);
}

/**
 * Executes `scenarioName` (`all`, `batch`, `osc52`, `interactive`, `panic`, or
 * `passthrough`) and returns the structured JSON report emitted by the CLI.
 */
export async function runScenario(scenarioName, rawRuntime) {
  const runtime = normalizeScenarioRuntime(rawRuntime);
  const scenarioPayload = await dispatchScenarioByName(scenarioName, runtime);
  return {
    layer: runtime.tmuxMode === null ? 3 : 4,
    platform: process.platform,
    arch: process.arch,
    program: runtime.program,
    tmuxConfig: runtime.tmuxMode,
    ...scenarioPayload,
  };
}
