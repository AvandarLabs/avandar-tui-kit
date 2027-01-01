/** The terminal laboratory in live Orca, driven by text only. */

import { runTermScenario } from '../../xterm/src/labs/term_lab/run_scenario.mjs';
import { SCENARIO_SUMMARIES } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    run: (runtime) => runTermScenario(createOrcaTermDriver(runtime), scenarioName),
  };
}

export default Object.freeze({
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
});
