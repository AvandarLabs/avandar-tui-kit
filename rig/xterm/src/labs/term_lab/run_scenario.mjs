/**
 * Runs one scenario of the terminal laboratory through any JavaScript driver.
 */

import { checkRun } from './checks.mjs';
import { collectEvidence } from './evidence.mjs';
import { listRuns } from './runs.mjs';

/**
 * Runs and checks every run of a scenario. A driver has a `configuration`, the
 * `measured` answers of that terminal, and `runLab(run, useSession)`. The
 * laboratory's scenarios in xterm.js and Orca call it.
 */
export async function runTermScenario(driver, scenarioName) {
  const { configuration, measured } = driver;
  const reports = [];
  for (const run of listRuns(scenarioName, configuration, measured)) {
    // Checked inside the session: a driver keeps the log of a session that
    // failed.
    const evidence = await driver.runLab(run, async (session) => {
      const collected = await collectEvidence(session, run);
      checkRun(scenarioName, run, { ...collected, configuration, measured });
      return collected;
    });
    reports.push({ run: run.name, exitCode: evidence.exitCode, numRecords: evidence.records.length });
  }
  return { scenario: scenarioName, runs: reports };
}
