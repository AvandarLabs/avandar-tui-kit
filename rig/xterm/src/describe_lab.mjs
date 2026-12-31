/**
 * Prints how to build a program, so the Orca and iTerm2 drivers read the same
 * descriptor files as this harness and keep no list of their own.
 */

import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { CliUsageError, hasHelpFlagBeforeDoubleDash } from './args.mjs';
import {
  buildCargoExampleArgs, createCliTheme, isDirectCliExecution, VALID_PROGRAM_NAME_PATTERN,
} from './harness.mjs';
import { findLab, loadLabs } from './lab_registry.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const MANIFEST_PATH = path.resolve(path.dirname(MODULE_FILE_PATH), '..', '..', '..', 'Cargo.toml');

const HELP_TEXT = `Usage:
  node rig/xterm/src/describe_lab.mjs <program> [--cargo-args]

Purpose:
  Print what a driver needs to build <program>, from its lab file.

Arguments:
  <program>              Cargo example binary name

Options:
  -h, --help             Show this help text on stdout and exit 0
  --cargo-args           Print the arguments of the Cargo build, one per line

Streams:
  stdout                 One JSON object with "package", "features" and "defaultScenario". A program
                         with no lab file has a null package and only the 'passthrough' scenario
  stderr                 Errors and recovery hints
`;

/** Returns `{ package, features, defaultScenario }` for `programName`. */
export function describeLab(labs, programName) {
  const lab = findLab(labs, programName);
  return {
    package: lab?.package ?? null,
    features: lab?.features ?? [],
    defaultScenario: lab?.defaultScenario ?? 'passthrough',
  };
}

function parseDescribeArgs(argv) {
  const programNames = argv.filter((token) => token !== '--cargo-args');
  if (programNames.length !== 1 || programNames[0].startsWith('-')) {
    throw new CliUsageError(
      'Expected exactly one <program>.',
      'Usage: node rig/xterm/src/describe_lab.mjs <program> [--cargo-args]',
    );
  }
  if (!VALID_PROGRAM_NAME_PATTERN.test(programNames[0])) {
    throw new CliUsageError(
      `Invalid <program> name '${programNames[0]}'.`,
      'Pass a valid Cargo example binary name: letters, digits, dashes and underscores.',
    );
  }
  return { programName: programNames[0], shouldPrintCargoArgs: argv.includes('--cargo-args') };
}

/** Runs the command line and returns its exit status (`0`, `1` or `2`). */
export async function runDescribeLabCli({
  argv = process.argv.slice(2), stdout = process.stdout, stderr = process.stderr, labs = null,
} = {}) {
  if (hasHelpFlagBeforeDoubleDash(argv)) {
    stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    const { programName, shouldPrintCargoArgs } = parseDescribeArgs(argv);
    const knownLabs = labs ?? (await loadLabs());
    const output = shouldPrintCargoArgs
      ? buildCargoExampleArgs(programName, MANIFEST_PATH, findLab(knownLabs, programName)).join('\n')
      : JSON.stringify(describeLab(knownLabs, programName));
    stdout.write(`${output}\n`);
    return 0;
  } catch (caughtError) {
    const theme = createCliTheme(stderr);
    stderr.write(`${theme.error}\u274c describe_lab.mjs: ${caughtError.message}${theme.reset}\n`);
    stderr.write(`  ${theme.warn}\u26a0\ufe0f ${caughtError.recoveryHint ?? 'Run it with --help.'}${theme.reset}\n`);
    return caughtError instanceof CliUsageError ? 2 : 1;
  }
}

if (isDirectCliExecution(MODULE_FILE_PATH)) {
  process.exitCode = await runDescribeLabCli();
}
