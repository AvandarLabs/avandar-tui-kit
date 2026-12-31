/** The rows a program shows, read the same way with and without tmux. */

/**
 * Returns the text of each visible row of the program's screen: tmux's own
 * copy of the pane inside tmux, and what xterm.js shows without it.
 */
export async function readScreenRows({ bridge, session, timeoutMs }) {
  return typeof session.captureScreenRows === 'function'
    ? session.captureScreenRows()
    : bridge.getScreenRows(timeoutMs);
}
