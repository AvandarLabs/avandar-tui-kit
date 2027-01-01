/**
 * Runs every probe section that needs no input, and checks the modes after it.
 */

import assert from 'node:assert/strict';

import { readJsonLines, waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

/** Runs the probe with `--batch` and returns its section records. */
export async function executeBatchScenario(runtime) {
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
