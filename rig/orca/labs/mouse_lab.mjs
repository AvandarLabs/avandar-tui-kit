/** The mouse laboratory in live Orca, driven by keys only. */

import { runKeyboardScenario } from './mouse_lab/keyboard.mjs';

export default Object.freeze({
  summary: 'Setup, cleanup and keyboard Copy. Options: --settings <json>',
  defaultScenario: 'keyboard',
  scenarios: {
    keyboard: {
      summary: "X1 and X13 with keys. '-- --query-modes' also checks each mode reply",
      isInAll: true,
      tmux: ['none'],
      run: runKeyboardScenario,
    },
  },
});
