/** Reads the clipboard of the machine itself, which only a run on Windows fills. */

import { spawnSync } from 'node:child_process';

const READ_COMMAND = '[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false);'
  + ' [Console]::Out.Write((Get-Clipboard -Raw))';

/** Longer than Windows PowerShell needs to start, and shorter than a look waits. */
const READ_TIMEOUT_MS = 10_000;

/**
 * Returns the text on the Windows clipboard, with `\n` for a line break, or why
 * it cannot be read. A look reads again until its text is there.
 */
export function readSystemClipboard({ spawn = spawnSync, environment = process.env } = {}) {
  // Under PowerShell 7, its module path would keep 5.1 from loading Get-Clipboard.
  const env = Object.fromEntries(
    Object.entries(environment).filter(([name]) => name.toLowerCase() !== 'psmodulepath'));
  const outcome = spawn('powershell.exe', ['-NoProfile', '-Command', READ_COMMAND],
    { encoding: 'utf8', env, timeout: READ_TIMEOUT_MS });
  if (outcome.status !== 0) return `unreadable: ${outcome.error?.message ?? outcome.stderr}`;
  return outcome.stdout.replaceAll('\r\n', '\n');
}
