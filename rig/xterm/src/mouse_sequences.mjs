/**
 * Terminal byte sequences the mouse_lab example writes, shared by the xterm.js
 * and Orca rigs. This module imports nothing so any rig can load it.
 */

/** Mouse modes the lab enables at startup: button and drag tracking with SGR encoding. */
export const SETUP_SEQUENCE = '\x1b[?1000h\x1b[?1002h\x1b[?1006h';

/** Every mouse mode the lab turns off on exit, whether or not it enabled it. */
export const TEARDOWN_SEQUENCE = '\x1b[?9l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1005l\x1b[?1006l\x1b[?1015l\x1b[?1016l';

/** Private modes the lab queries with DECRQM when run with `--query-modes`. */
export const QUERY_MODES = Object.freeze([9, 1000, 1002, 1003, 1005, 1006, 1015, 1016]);
