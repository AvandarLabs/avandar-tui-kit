/**
 * Every mouse laboratory scenario name with its one-line summary, in run order.
 * The lab descriptor lists them, and the `mouse` scenario runs each of the
 * rest.
 */
export const SCENARIO_SUMMARIES = Object.freeze({
  mouse: 'Every scenario below, one after another',
  x1: 'Clean exit, and mode queries before and after',
  x2: 'Cleanup after a panic',
  x3: 'Hover is ignored, also with pass-through on',
  x4: 'A click names its target',
  x5: 'A drag selects and copies the exact text',
  x6: 'Double and triple clicks select words and lines',
  x7: 'Dragging past an edge scrolls through history',
  x8: 'The wheel scrolls the pane under the pointer',
  x9: 'The wheel during a drag extends the selection',
  x10: 'Clicks, drags and the wheel pass through to a pane',
  x11: 'Shift and Alt drags',
  x12: 'The wheel becomes arrow keys on the alternate screen',
  x13: 'Selecting and copying with keys only',
  x14: 'Buttons and Control in rapid clicks',
});
