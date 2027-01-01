/**
 * tmux versions whose measured behavior differs enough to change an assertion.
 */

/**
 * Checks whether `tmuxVersion` identifies a `tmux 3.3` server (`tmux 3.3`,
 * `tmux 3.3a`) so handshake and right-click assertions apply 3.3 rules.
 */
export function isTmux33Version(tmuxVersion) {
  return /^tmux 3\.3(?:[^0-9]|$)/.test(tmuxVersion ?? '');
}
