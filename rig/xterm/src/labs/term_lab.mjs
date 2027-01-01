/** The terminal laboratory: borrowing the terminal and giving it back. */

import { runTermScenario } from './term_lab/run_scenario.mjs';
import { SCENARIO_SUMMARIES } from './term_lab/runs.mjs';
import { createXtermDriver } from './term_lab/xterm_driver.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: (runtime) => runTermScenario(createXtermDriver(runtime), scenarioName),
  };
}

export default Object.freeze({
  package: 'avandar-tui-term',
  features: ['mouse'],
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
});
