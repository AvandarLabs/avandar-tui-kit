/** Reads the clipboard of the machine itself, which only a run on Windows fills. */

import { spawnSync } from 'node:child_process';

const READ_COMMAND = '[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false);'
  + ' [Console]::Out.Write((Get-Clipboard -Raw))';

/** Returns the text on the Windows clipboard, with `\n` for a line break. */
export function readSystemClipboard() {
  const outcome = spawnSync('powershell.exe', ['-NoProfile', '-Command', READ_COMMAND], { encoding: 'utf8' });
  if (outcome.status !== 0) {
    throw new Error(`Get-Clipboard failed: ${outcome.error?.message ?? outcome.stderr}`);
  }
  return outcome.stdout.replaceAll('\r\n', '\n');
}
