/** The capability probe in live Orca: what the terminal answers. */

import { runToExit } from './support/terminal_session.mjs';

// The probe's own option, which it takes once.
const BATCH_OPTION = '--batch';

async function runBatch(runtime) {
  const otherArgs = runtime.programArgs.filter((argument) => argument !== BATCH_OPTION);
  const records = await runToExit(runtime, [BATCH_OPTION, ...otherArgs]);
  return records.filter((record) => ['section', 'summary'].includes(record.kind));
}

export default Object.freeze({
  summary: 'What the terminal answers. Options: --osc52 <token>, --osc52-form <auto|plain|tmux|both>, --push-kitty',
  defaultScenario: 'batch',
  scenarios: {
    batch: {
      summary: "Every section that needs no input. Example: '--osc52 tuikit-orca-osc52-probe'",
      isInAll: true,
      tmux: ['none', 'stock', 'full'],
      run: runBatch,
    },
  },
});
