/**
 * The managed-session lifecycle every scenario shares: start the browser
 * bridge, spawn the program with a readiness log, archive the log, and always
 * clean up the session, bridge and scratch directory.
 */

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { startBrowserBridge } from '../bridge_server.mjs';
import { archiveSessionProbeLog, buildSessionArchiveLabel, createLifecycleDiagnostics } from '../log_archive.mjs';

const DEFAULT_TERMINAL_COLS = 100;
const DEFAULT_TERMINAL_ROWS = 30;
const BOOLEAN_PROBE_FLAGS = new Set(['--batch', '--push-kitty']);
const VALUE_PROBE_FLAGS = new Set(['--log', '--osc52', '--osc52-form']);

/**
 * Merges harness-managed `capability_probe` flags with forwarded `extraArgs`,
 * giving `managedArgs` precedence on duplicate probe flags while preserving
 * unknown flags for custom `<program>` runs.
 */
export function mergeProbeArgs(managedArgs = [], extraArgs = []) {
  const combinedTokens = [...managedArgs, ...extraArgs];
  const initialState = {
    mergedArgs: [],
    seenProbeFlags: new Set(),
    shouldSkipNext: false,
  };
  const reduced = combinedTokens.reduce((state, token, index) => {
    if (state.shouldSkipNext) {
      return { ...state, shouldSkipNext: false };
    }
    const equalsOffset = token.indexOf('=');
    const inlineFlag = equalsOffset > 0 ? token.slice(0, equalsOffset) : null;
    if (BOOLEAN_PROBE_FLAGS.has(token)) {
      if (!state.seenProbeFlags.has(token)) {
        state.seenProbeFlags.add(token);
        state.mergedArgs.push(token);
      }
      return state;
    }
    if (VALUE_PROBE_FLAGS.has(token)) {
      const valueToken = combinedTokens[index + 1];
      if (!state.seenProbeFlags.has(token)) {
        state.seenProbeFlags.add(token);
        state.mergedArgs.push(token);
        if (valueToken !== undefined) {
          state.mergedArgs.push(valueToken);
        }
      }
      return { ...state, shouldSkipNext: true };
    }
    if (inlineFlag !== null && VALUE_PROBE_FLAGS.has(inlineFlag)) {
      if (!state.seenProbeFlags.has(inlineFlag)) {
        state.seenProbeFlags.add(inlineFlag);
        state.mergedArgs.push(token);
      }
      return state;
    }
    state.mergedArgs.push(token);
    return state;
  }, initialState);
  return reduced.mergedArgs;
}

function waitBrieflyForSessionExit(exitPromise, maxWaitMs = 1500) {
  if (!exitPromise || typeof exitPromise.then !== 'function') {
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    const fallbackTimer = setTimeout(resolve, maxWaitMs);
    fallbackTimer.unref?.();
    const finishWait = () => {
      clearTimeout(fallbackTimer);
      resolve();
    };
    exitPromise.then(finishWait, finishWait);
  });
}

/**
 * Disposes `session`, closes `bridge`, and removes `scratchDir` across scenario
 * teardown, rethrowing the first cleanup error if any step fails.
 */
export async function cleanupManagedSession(session, bridge, scratchDir, diagnostics = createLifecycleDiagnostics({ env: {} })) {
  let firstCleanupError = null;
  try {
    await diagnostics.run('session-dispose', () => session?.dispose?.());
    await diagnostics.run('cleanup-exit-wait', () => waitBrieflyForSessionExit(session?.exitPromise));
  } catch (sessionError) {
    firstCleanupError ??= sessionError;
  }
  try {
    await diagnostics.run('bridge-close', () => bridge?.close?.());
  } catch (bridgeError) {
    firstCleanupError ??= bridgeError;
  }
  try {
    diagnostics.runSync('scratch-remove', () => fs.rmSync(scratchDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 }));
  } catch (removeError) {
    firstCleanupError ??= removeError;
  }
  if (firstCleanupError !== null) {
    throw firstCleanupError;
  }
}

async function finalizeManagedSession(
  session,
  bridge,
  scratchDir,
  archiveOptions,
  hasPrimaryError,
  diagnostics,
) {
  try {
    diagnostics.runSync('archive', () => archiveSessionProbeLog(archiveOptions));
  } catch (archiveError) {
    if (!hasPrimaryError) {
      throw archiveError;
    }
  } finally {
    await cleanupManagedSession(session, bridge, scratchDir, diagnostics);
  }
}

/** Runs one example using the shared bridge, readiness log, archive, and cleanup lifecycle. */
export async function withManagedSession(runtime, managedArgs, runWithContext, sessionLabel = null) {
  const session = buildSessionArchiveLabel(runtime, managedArgs, sessionLabel);
  const diagnostics = (runtime.diagnostics ?? createLifecycleDiagnostics()).withLabels({ session });
  return diagnostics.run('scenario', () => executeManagedSession(runtime, managedArgs, runWithContext, sessionLabel, diagnostics));
}

async function executeManagedSession(runtime, managedArgs, runWithContext, sessionLabel, diagnostics) {
  const scratchDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-xterm-'));
  const logPath = path.join(scratchDir, 'probe.jsonl');
  const label = buildSessionArchiveLabel(runtime, managedArgs, sessionLabel);
  let bridge = null;
  let session = null;
  let hasPrimaryError = false;
  try {
    bridge = await diagnostics.run('bridge-start', () => (runtime.createBridge ?? startBrowserBridge)({
      cols: DEFAULT_TERMINAL_COLS,
      rows: DEFAULT_TERMINAL_ROWS,
      headless: true,
      timeoutMs: runtime.timeoutMs,
      diagnostics,
    }));
    session = await diagnostics.run('pty-spawn', () => runtime.createSession({
      programPath: runtime.programPath,
      programArgs: mergeProbeArgs(['--log', logPath, ...managedArgs], runtime.extraArgs),
      cols: DEFAULT_TERMINAL_COLS,
      rows: DEFAULT_TERMINAL_ROWS,
      bridge,
      tmuxMode: runtime.tmuxMode,
      timeoutMs: runtime.timeoutMs,
      scratchDir,
      diagnostics,
    }));
    diagnostics = diagnostics.withLabels({ ptyPid: session.pid ?? null });
    diagnostics.record('pty-created', 'return');
    return await diagnostics.run('scenario-callback', () => runWithContext({
      bridge,
      session,
      logPath,
      timeoutMs: runtime.timeoutMs,
      tmuxMode: runtime.tmuxMode,
      diagnostics,
    }));
  } catch (caughtError) {
    hasPrimaryError = true;
    throw caughtError;
  } finally {
    const archiveOptions = { logPath, label, tmuxMode: runtime.tmuxMode };
    await finalizeManagedSession(session, bridge, scratchDir, archiveOptions, hasPrimaryError, diagnostics);
  }
}
