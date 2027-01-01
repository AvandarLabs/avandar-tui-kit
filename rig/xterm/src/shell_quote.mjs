/**
 * Returns `value` as one single-quoted word of a POSIX shell. For example, for
 * a path in a command line handed to tmux or to a terminal.
 */
export function toShellQuoted(value) {
  return `'${String(value).replaceAll("'", "'\\''")}'`;
}
