import { runTermScenario } from '../../xterm/src/labs/term_lab/run_scenario.mjs';
import { listScenarios } from '../../xterm/src/labs/term_lab/runs.mjs';
import { createOrcaTermDriver } from './term_lab/orca_driver.mjs';

/**
 * Orca writes OSC 52 to the clipboard of its machine, which no run may touch.
 * Only stock tmux keeps a copy from reaching it.
 */
const ORCA_TMUX = Object.freeze({ clipboard: ['stock'] });

function createScenario({ name, summary, tmux }) {
  return {
    summary,
    isInAll: true,
    tmux: ORCA_TMUX[name] ?? tmux,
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
