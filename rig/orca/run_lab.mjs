/** Finds the Orca scenarios of a program in `labs/<program>.mjs` and runs one. */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { TMUX_CONFIGURATIONS } from '../xterm/src/lab_registry.mjs';
import { runToExit } from './labs/support/terminal_session.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const LABS_DIRECTORY = path.join(path.dirname(MODULE_FILE_PATH), 'labs');

const HELP_TEXT = `Usage:
  node rig/orca/run_lab.mjs list
  node rig/orca/run_lab.mjs check <program> <scenario> <tmux>
  node rig/orca/run_lab.mjs run <program> <scenario> <tmux> <timeout-ms> <orca-cli> <tmux-cli> <binary> [program_args...]

Purpose:
  The part of 'just orca' (rig/orca/run.sh) that reads the lab files and talks
  to Orca. run.sh finds the tools, builds the program and fills in the arguments.

Commands:
  list                   Print every program with a lab file and its scenarios
  check                  Exit 0 when the scenario exists and applies, 2 when not
  run                    Run it in an unfocused Orca terminal

Arguments:
  <scenario>             A scenario of the lab, 'all', or 'passthrough' for any program.
                         An empty string selects the lab's default
  <tmux>                 none, stock or full
  <timeout-ms>           Longest wait for one condition, in milliseconds
  <tmux-cli>             tmux executable, or an empty string with <tmux> none

Options:
  -h, --help             Show this help text on stdout and exit 0. After <binary>
                         it is one of [program_args...]

Environment:
  TUIKIT_ORCA_DONE_LINE  Line for stderr after a run that succeeded

Streams:
  stdout                 JSON lines: the records of a scenario, or its result
  stderr                 Errors and recovery hints
`;

class LabUsageError extends Error {
  constructor(message, recoveryHint) {
    super(message);
    this.recoveryHint = recoveryHint;
  }
}

function listProgramNames(directory) {
  return fs.readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.mjs'))
    .map((entry) => path.basename(entry.name, '.mjs'))
    .sort();
}

async function readLab(program, directory) {
  if (!listProgramNames(directory).includes(program)) {
    throw new LabUsageError(
      `'${program}' has no lab file for Orca.`,
      `Add 'rig/orca/labs/${program}.mjs', or drive the program yourself with '--interactive'.`,
    );
  }
  let lab;
  try {
    lab = (await import(pathToFileURL(path.join(directory, `${program}.mjs`)).href)).default;
  } catch (error) {
    throw createLabFileError(program, `cannot be loaded: ${error.message}`);
  }
  const badField = findBadField(lab);
  if (badField !== null) throw createLabFileError(program, `has a missing or invalid '${badField}'`);
  return lab;
}

function createLabFileError(program, problem) {
  return Object.assign(new Error(`rig/orca/labs/${program}.mjs ${problem}`),
    { recoveryHint: 'Correct that lab file, then retry.' });
}

/** Returns the first field of `lab` that is missing or of the wrong kind, or null. */
function findBadField(lab) {
  if (typeof lab?.summary !== 'string') return 'summary';
  if (typeof lab.scenarios !== 'object' || lab.scenarios === null) return 'scenarios';
  for (const [scenarioName, scenario] of Object.entries(lab.scenarios)) {
    const badField = findBadScenarioField(scenario);
    if (badField !== null) return `scenarios.${scenarioName}.${badField}`;
  }
  const isKnownDefault = lab.defaultScenario === 'all' || Object.hasOwn(lab.scenarios, lab.defaultScenario);
  return isKnownDefault ? null : 'defaultScenario';
}

function findBadScenarioField(scenario) {
  if (typeof scenario?.summary !== 'string') return 'summary';
  if (typeof scenario.isInAll !== 'boolean') return 'isInAll';
  const isTmuxSubset = Array.isArray(scenario.tmux) && scenario.tmux.length > 0
    && scenario.tmux.every((tmuxName) => TMUX_CONFIGURATIONS.includes(tmuxName));
  if (!isTmuxSubset) return 'tmux';
  return typeof scenario.run === 'function' ? null : 'run';
}

const passthrough = Object.freeze({
  tmux: ['none', 'stock', 'full'],
  run: (runtime) => runToExit(runtime, runtime.programArgs),
});

function createAllScenario(lab, tmuxName) {
  const applicable = Object.entries(lab.scenarios)
    .filter(([, scenario]) => scenario.isInAll && scenario.tmux.includes(tmuxName));
  return {
    tmux: applicable.length > 0 ? [tmuxName] : [],
    async run(runtime) {
      const results = { scenario: 'all' };
      for (const [scenarioName, scenario] of applicable) results[scenarioName] = await scenario.run(runtime);
      return results;
    },
  };
}

/**
 * Returns the scenario `run.sh` asked for, or throws an error with a
 * `recoveryHint` when the program has none of that name, or none for `tmuxName`.
 */
export async function selectScenario(program, scenarioName, tmuxName, directory = LABS_DIRECTORY) {
  if (scenarioName === 'passthrough') return passthrough;
  const lab = await readLab(program, directory);
  const selectedName = scenarioName === '' ? lab.defaultScenario : scenarioName;
  const scenario = selectedName === 'all' ? createAllScenario(lab, tmuxName)
    : Object.hasOwn(lab.scenarios, selectedName) ? lab.scenarios[selectedName] : null;
  if (scenario === null) {
    throw new LabUsageError(
      `'${program}' has no Orca scenario '${selectedName}'.`,
      `Expected one of: all, ${Object.keys(lab.scenarios).join(', ')}, passthrough.`,
    );
  }
  if (!scenario.tmux.includes(tmuxName)) {
    throw new LabUsageError(
      `Scenario '${selectedName}' of '${program}' does not apply with tmux '${tmuxName}'.`,
      "Use another '--tmux' value, or '--interactive' to drive the program yourself.",
    );
  }
  return scenario;
}

/** Formats every lab and its scenarios for the help text of `run.sh`. */
export async function formatLabList(directory = LABS_DIRECTORY) {
  const lines = [];
  for (const program of listProgramNames(directory)) {
    const lab = await readLab(program, directory);
    lines.push(`  ${program}: ${lab.summary} (default: '${lab.defaultScenario}')`);
    for (const [scenarioName, scenario] of Object.entries(lab.scenarios)) {
      const limits = scenario.tmux.length < 3 ? ` (only tmux ${scenario.tmux.join(', ')})` : '';
      lines.push(`    ${scenarioName.padEnd(21)}${scenario.summary}${limits}`);
    }
  }
  return `${lines.join('\n')}\n`;
}

async function runCommand([command, program, scenarioName, tmuxName, ...rest]) {
  if (command === 'list') return process.stdout.write(await formatLabList());
  if (!['check', 'run'].includes(command) || !['none', 'stock', 'full'].includes(tmuxName)) {
    throw new LabUsageError('Missing or invalid arguments.', "Run 'just orca --help' for the public command.");
  }
  const scenario = await selectScenario(program, scenarioName, tmuxName);
  if (command === 'check') return true;
  const [timeoutText, orcaBinary, tmuxBinary, binaryPath, ...programArgs] = rest;
  const result = await scenario.run({
    program, orcaBinary, tmuxBinary, binaryPath, programArgs,
    tmuxMode: tmuxName === 'none' ? null : tmuxName, timeoutMs: Number(timeoutText),
  });
  const records = Array.isArray(result) ? result : [result];
  process.stdout.write(records.map((record) => `${JSON.stringify(record)}\n`).join(''));
  const doneLine = process.env.TUIKIT_ORCA_DONE_LINE;
  return doneLine ? process.stderr.write(`${doneLine}\n`) : true;
}

async function main(argv) {
  // Everything after the binary of `run` belongs to the program.
  const ownArgs = argv[0] === 'run' ? argv.slice(0, 8) : argv;
  if (ownArgs.includes('-h') || ownArgs.includes('--help')) {
    process.stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    await runCommand(argv);
    return 0;
  } catch (error) {
    const report = `\u274c run_lab.mjs: ${error.message}\n  \u26a0\ufe0f ${error.recoveryHint ?? 'Read the output above.'}\n`;
    // A stopped run still has waits pending, which would keep Node alive.
    process.stderr.write(report, () => { if (error.isStop) process.exit(1); });
    return error instanceof LabUsageError ? 2 : 1;
  }
}

// Node loads a module by its real path, while argv[1] can go through a symlink.
// The harness has the same check, but it needs packages this script runs without.
if (process.argv[1] && fs.existsSync(process.argv[1])
  && fs.realpathSync(process.argv[1]) === fs.realpathSync(MODULE_FILE_PATH)) {
  // The terminal that showed stderr may be gone by the time the run is stopped.
  process.stderr.on('error', () => {});
  process.exitCode = await main(process.argv.slice(2));
}
