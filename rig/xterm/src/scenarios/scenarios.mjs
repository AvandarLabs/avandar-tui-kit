/**
 * Scenario coordinator (`batch`, `osc52`, `interactive`, `panic`, `all`, and
 * `passthrough`) shared by direct xterm.js and private-socket tmux runs.
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { MOUSE_SCENARIOS } from '../args.mjs';
import { executeBatchScenario } from '../labs/capability_probe/batch.mjs';
import { executeInteractiveScenario } from '../labs/capability_probe/interactive.mjs';
import { executeOsc52Scenario } from '../labs/capability_probe/osc52.mjs';
import { executePanicScenario } from '../labs/capability_probe/panic.mjs';
import { runMouseScenario } from '../labs/mouse_lab/scenarios.mjs';
import { withManagedSession } from '../labs/support/managed_session.mjs';
import { startPtySession } from '../pty_session.mjs';
import { readJsonLines } from '../ready_waiter.mjs';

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
    return executeInteractiveScenario(runtime);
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
    const interactive = await executeInteractiveScenario(runtime);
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
