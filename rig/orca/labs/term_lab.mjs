import { runTermScenario } from '../../xterm/src/labs/term_lab/run_scenario.mjs';
import { listScenarios } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

function createScenario({ name, summary, tmux }) {
  return {
    summary,
    isInAll: true,
    tmux,
    run: (runtime) => runTermScenario(createOrcaTermDriver(runtime), name),
  };
}

/** The terminal laboratory in live Orca, driven by text only. */
export default Object.freeze({
  summary: 'Setup and cleanup, typed keys, colors and the clipboard',
  defaultScenario: 'all',
  scenarios: Object.fromEntries(
    listScenarios('orca').map((scenario) => [scenario.name, createScenario(scenario)]),
  ),
});
