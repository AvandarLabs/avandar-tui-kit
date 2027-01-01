/** Runs one scenario of the terminal laboratory through any JavaScript driver. */

import { checkRun } from './checks.mjs';
import { collectEvidence } from './evidence.mjs';
import { listRuns } from './runs.mjs';

/**
 * Runs and checks every run of a scenario. A driver has a `configuration`, the
 * `measured` answers of that terminal, and `runLab(run, useSession)`.
 */
export async function runTermScenario(driver, scenarioName) {
  const { configuration, measured } = driver;
  const reports = [];
  for (const run of listRuns(scenarioName, configuration)) {
    const evidence = await driver.runLab(run, (session) => collectEvidence(session, run));
    checkRun(scenarioName, run, { ...evidence, configuration, measured });
    reports.push({ run: run.name, exitCode: evidence.exitCode, numRecords: evidence.records.length });
  }
  return { scenario: scenarioName, runs: reports };
}
