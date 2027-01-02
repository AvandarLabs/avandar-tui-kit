/**
 * Runs one scenario of the terminal laboratory through any JavaScript driver.
 */

import { checkRun } from './checks.mjs';
import { collectEvidence } from './evidence.mjs';
import { getRecordsOfKind } from './records.mjs';
import { listRuns } from './runs.mjs';

/**
 * Shows how long each copy by a tool of a real clipboard took, on standard
 * error so that it is in the log of CI. Every run is a process of its own, and
 * so starts its tool anew. The first of a job is the coldest.
 */
function logCopyTimes(run, records) {
  getRecordsOfKind(records, 'clipboard').forEach(({ route, delivery, failures, timeout_ms: limit, elapsed_ms: time }) => {
    process.stderr.write(`${run.name}: copy by ${route} ${delivery} in ${time} ms, limit ${limit} ms,`
      + ` failures ${JSON.stringify(failures)}\n`);
  });
}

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
      // Also when the text read back is wrong: the time is known by then.
      const collected = await collectEvidence(session, run).finally(() => {
        if (scenarioName === 'clipboard-tools') logCopyTimes(run, session.readRecords());
      });
      checkRun(scenarioName, run, { ...collected, configuration, measured });
      return collected;
    });
    const copyTimes = getRecordsOfKind(evidence.records, 'clipboard').map((record) => record.elapsed_ms);
    reports.push({
      run: run.name, exitCode: evidence.exitCode, numRecords: evidence.records.length,
      ...(scenarioName === 'clipboard-tools' ? { copyTimesMs: copyTimes } : {}),
    });
  }
  return { scenario: scenarioName, runs: reports };
}
