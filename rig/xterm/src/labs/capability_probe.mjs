/** The capability probe: what a terminal answers, delivers and gives back. */

import { executeBatchScenario } from './capability_probe/batch.mjs';
import { executeInteractiveScenario } from './capability_probe/interactive.mjs';
import { executeOsc52Scenario } from './capability_probe/osc52.mjs';
import { executePanicScenario } from './capability_probe/panic.mjs';
import { buildMeasuredPath } from './support/measured.mjs';

const EVERYWHERE = Object.freeze({
  isInAll: true,
  tmux: ['none', 'stock', 'full'],
  platforms: ['linux', 'macos', 'windows'],
});

export default Object.freeze({
  package: 'rig-probe',
  features: [],
  summary: 'What the terminal answers, delivers and gives back',
  defaultScenario: 'all',
  timeoutMs: 20000,
  scenarios: {
    batch: {
      ...EVERYWHERE,
      summary: 'Every section that needs no input, and the modes after it',
      run: executeBatchScenario,
    },
    osc52: {
      ...EVERYWHERE,
      summary: 'Who receives clipboard text in each OSC 52 form',
      run: executeOsc52Scenario,
    },
    interactive: {
      ...EVERYWHERE,
      summary: 'Pointer, keyboard, paste, focus and Kitty Enter',
      run: executeInteractiveScenario,
    },
    panic: {
      ...EVERYWHERE,
      summary: 'F12 panics on purpose, and every mode goes off',
      run: executePanicScenario,
    },
  },
  ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
  baselineFor: ({ platform, tmux }) => buildMeasuredPath({ platform, tmux }),
});
