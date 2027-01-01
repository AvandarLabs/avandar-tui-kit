import { SCENARIO_SUMMARIES } from './mouse_lab/scenario_summaries.mjs';
import { runMouseScenario } from './mouse_lab/scenarios.mjs';

function createScenario(scenarioName) {
  return {
    summary: SCENARIO_SUMMARIES[scenarioName],
    isInAll: scenarioName !== 'mouse',
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: (runtime) => runMouseScenario(runtime, scenarioName),
  };
}

/** The mouse laboratory: gestures, selection, routing and pass-through. */
export default Object.freeze({
  package: 'ratatui-mouse',
  features: ['vt100'],
  summary: 'Mouse gestures, selection, routing and pass-through',
  defaultScenario: 'mouse',
  timeoutMs: 20000,
  scenarios: Object.fromEntries(
    Object.keys(SCENARIO_SUMMARIES).map((scenarioName) => [scenarioName, createScenario(scenarioName)]),
  ),
  ci: { scenario: 'mouse', tmux: ['none', 'stock', 'full'] },
});
