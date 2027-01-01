/** Panics the probe on purpose and checks that the terminal is given back. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';
import { shouldExpectOuterMouseEvents, waitForReadyOuterTerminalModes } from './interactive.mjs';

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
  // Windows ConPTY owns outer DECSET 1004 (`?1004h`) until `ClosePseudoConsole`
  // (`dispose()`).
  assert.equal(terminalStateAfterPanic.sendFocusMode, process.platform === 'win32');

  return {
    scenario: 'panic',
    exitCode: exitOutcome.exitCode,
    signal: exitOutcome.signal,
    terminalStateBeforePanic,
    terminalStateAfterPanic,
  };
}

/**
 * Triggers the F12 test panic and returns the terminal state before and after.
 */
export async function executePanicScenario(runtime) {
  return withManagedSession(runtime, [], runPanicInSession, 'panic');
}
