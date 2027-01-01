/** Reads the paths out of the command the session asks Orca to run. */

import path from 'node:path';

/** The run directory, which the command names once as `d=...`. */
export function findRunDirectory(command) {
  // The assignment ends where the start marker's command begins: the path may hold a `;`.
  const assignment = command.match(/\bd=([\s\S]*?);echo \$\$ /)[1];
  return assignment.match(/((?:[A-Za-z]:)?[\\/][^']*tuikit-orca\.\w+)'/)[1];
}

/** The log and the exit status file of the run. */
export function readCommandPaths(command) {
  const directory = findRunDirectory(command);
  return { logPath: path.join(directory, 'probe.jsonl'), exitPath: path.join(directory, 'exit_code') };
}
