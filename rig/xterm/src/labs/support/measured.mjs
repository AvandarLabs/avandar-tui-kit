/** The answers each terminal configuration was measured to give, from `rig/expected`. */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..', '..',
);

/**
 * Returns the repository-relative path of the measured answers for a
 * `{ platform, tmux }` configuration, or `null` where none were recorded.
 * `terminal` is `xterm` for the browser harness and `orca` for live Orca, whose
 * two recordings are shared by every tmux configuration.
 */
export function buildMeasuredPath({ terminal = 'xterm', platform, tmux = 'none' }) {
  const tmuxPart = tmux === 'none' ? '' : terminal === 'orca' ? '-tmux' : `-tmux-${tmux}`;
  const platformPart = terminal === 'orca' ? '' : `-${platform}`;
  const relativePath = `rig/expected/${terminal}${tmuxPart}${platformPart}.json`;
  return fs.existsSync(path.join(REPOSITORY_ROOT, relativePath)) ? relativePath : null;
}

/** Reads the measured answers for `configuration`, failing where none were recorded. */
export function readMeasured(configuration) {
  const relativePath = buildMeasuredPath(configuration);
  if (relativePath === null) {
    throw new Error(`No answers were measured for ${JSON.stringify(configuration)}.`);
  }
  return JSON.parse(fs.readFileSync(path.join(REPOSITORY_ROOT, relativePath), 'utf8'));
}
