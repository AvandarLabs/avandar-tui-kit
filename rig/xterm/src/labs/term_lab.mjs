import { runTermScenario } from './term_lab/run_scenario.mjs';
import { listScenarios } from './term_lab/runs.mjs';
import { createXtermDriver } from './term_lab/xterm_driver.mjs';

function createScenario({ name, summary, tmux, platforms }) {
  return {
    summary,
    isInAll: true,
    tmux,
    platforms,
    run: (runtime) => runTermScenario(createXtermDriver(runtime), name),
  };
}

/** The terminal laboratory: borrowing the terminal and giving it back. */
export default Object.freeze({
  package: 'avandar-tui-term',
  features: ['mouse'],
  summary: 'Setup and cleanup after an exit, an error and a panic',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: Object.fromEntries(
    listScenarios('xterm').map((scenario) => [scenario.name, createScenario(scenario)]),
  ),
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
});
