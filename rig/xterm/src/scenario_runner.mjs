/**
 * Runs one scenario of a laboratory, or all that apply, or a program that has
 * no laboratory file, shared by direct xterm.js and private-socket tmux runs.
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { createConfiguration, listScenariosInAll } from './lab_registry.mjs';
import { withManagedSession } from './labs/support/managed_session.mjs';
import { startPtySession } from './pty_session.mjs';
import { readJsonLines } from './ready_waiter.mjs';

function createDefaultPtySession({ programPath, programArgs, ...options }) {
  return startPtySession({ command: programPath, args: programArgs, ...options });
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
    configuration: createConfiguration(runtime.tmuxMode),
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

async function runEveryScenario(lab, runtime) {
  const applicableScenarios = listScenariosInAll(lab, runtime.configuration);
  assert.ok(applicableScenarios.length > 0, `no scenario of '${lab.name}' applies here`);
  const results = {};
  for (const [scenarioName, scenario] of applicableScenarios) {
    results[scenarioName] = await scenario.run(runtime);
  }
  return { scenario: 'all', ...results };
}

function runScenarioByName(scenarioName, runtime, lab) {
  if (scenarioName === 'passthrough') {
    return executePassthroughScenario(runtime);
  }
  if (lab !== null && scenarioName === 'all') {
    return runEveryScenario(lab, runtime);
  }
  if (lab === null || !Object.hasOwn(lab.scenarios, scenarioName)) {
    throw new Error(`Unsupported scenario '${scenarioName}'.`);
  }
  return lab.scenarios[scenarioName].run(runtime);
}

/**
 * Executes `scenarioName` of `lab` (`all` runs every scenario that applies, one
 * after another) and returns the structured JSON report emitted by the CLI. A
 * program with no lab file has `passthrough` only, and passes `null`.
 */
export async function runScenario(scenarioName, rawRuntime, lab = null) {
  const runtime = normalizeScenarioRuntime(rawRuntime);
  const scenarioPayload = await runScenarioByName(scenarioName, runtime, lab);
  return {
    layer: runtime.tmuxMode === null ? 3 : 4,
    platform: process.platform,
    arch: process.arch,
    program: runtime.program,
    tmuxConfig: runtime.tmuxMode,
    // A lab that names its own scenario in the payload replaces this.
    scenario: scenarioName,
    ...scenarioPayload,
  };
}
