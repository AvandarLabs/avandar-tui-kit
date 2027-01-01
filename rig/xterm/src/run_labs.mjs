import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { CliUsageError, hasHelpFlagBeforeDoubleDash, VALID_TMUX_CONFIGS } from './args.mjs';
import { compareReportAgainstExpected } from './expected_compare.mjs';
import { createCliTheme, isDirectCliExecution, writeErrorWithHint } from './harness.mjs';
import { canRunScenario, createConfiguration, loadLabs } from './lab_registry.mjs';
import { REPOSITORY_ROOT } from './repository_root.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const SOURCE_DIRECTORY = path.dirname(MODULE_FILE_PATH);

const HELP_TEXT = `Usage:
  node rig/xterm/src/run_labs.mjs [--tmux <stock|full>] --log-dir <dir>

Purpose:
  Run what every lab file asks of CI on this platform. Each lab runs even when
  an earlier one failed, and the command fails when any of them did.

Options:
  -h, --help             Show this help text on stdout and exit 0
  --tmux <stock|full>    Run inside a private tmux server (default: xterm.js alone)
  --log-dir <dir>        Directory for each lab's logs and its report, <program>/report.json

Streams:
  stdout                 Nothing
  stderr                 The output of each lab, skipped labs, compared baselines, and the summary

Examples:
  node rig/xterm/src/run_labs.mjs --log-dir target/labs
  node rig/xterm/src/run_labs.mjs --tmux full --log-dir target/labs-tmux-full
`;

/** Parses the command line into `{ tmuxMode, logDirectory }`. */
export function parseRunLabsArgs(argv) {
  const optionPairs = Array.from(
    { length: Math.ceil(argv.length / 2) },
    (_, pairIndex) => [argv[pairIndex * 2], argv[pairIndex * 2 + 1]],
  );
  const options = optionPairs.reduce((parsedOptions, [optionName, optionValue]) => {
    if (!['--tmux', '--log-dir'].includes(optionName) || parsedOptions.has(optionName)) {
      throw new CliUsageError(`Unexpected argument '${optionName}'.`, "Run with '--help' to see the options.");
    }
    if (!optionValue || optionValue.startsWith('--')) {
      throw new CliUsageError(`Option '${optionName}' requires a value.`, "Run with '--help' to see the options.");
    }
    return parsedOptions.set(optionName, optionValue);
  }, new Map());
  const tmuxMode = options.get('--tmux') ?? null;
  if (tmuxMode !== null && !VALID_TMUX_CONFIGS.includes(tmuxMode)) {
    throw new CliUsageError(`Invalid tmux configuration '${tmuxMode}'.`, "Pass '--tmux stock' or '--tmux full'.");
  }
  if (!options.has('--log-dir')) {
    throw new CliUsageError("Missing required option '--log-dir'.", 'Pass a directory, for example: --log-dir target/labs');
  }
  return { tmuxMode, logDirectory: path.resolve(options.get('--log-dir')) };
}

function buildSkipReason(lab, { platform, tmux }) {
  if (!lab.ci.tmux.includes(tmux)) {
    return `ci.tmux does not list '${tmux}'`;
  }
  return canRunScenario(lab, lab.ci.scenario, { platform, tmux })
    ? null
    : `scenario '${lab.ci.scenario}' does not apply to ${platform} with tmux '${tmux}'`;
}

/**
 * Lists the labs whose `ci` entry applies to a `{ platform, tmux }`
 * configuration.
 */
export function selectCiLabs(labs, configuration) {
  return labs.filter((lab) => buildSkipReason(lab, configuration) === null);
}

/**
 * Runs one lab in a process of its own, with its report in `reportPath`, and
 * resolves to the exit status, which is `null` when a signal ended it.
 */
export function runLabProcess({ lab, tmuxMode, labLogDirectory, reportPath }) {
  const [scriptName, ...configurationArgs] = tmuxMode === null
    ? ['harness.mjs']
    : ['tmux_session.mjs', tmuxMode];
  const reportFile = fs.openSync(reportPath, 'w');
  const child = spawn(
    process.execPath,
    [path.join(SOURCE_DIRECTORY, scriptName), ...configurationArgs, lab.name, lab.ci.scenario],
    {
      cwd: REPOSITORY_ROOT,
      env: { ...process.env, RIG_XTERM_LOG_DIR: labLogDirectory },
      stdio: ['ignore', reportFile, 'inherit'],
    },
  );
  return new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', resolve);
  }).finally(() => fs.closeSync(reportFile));
}

function parseReportObject(reportText) {
  try {
    const report = JSON.parse(reportText);
    return report !== null && typeof report === 'object' ? report : null;
  } catch {
    return null;
  }
}

// An exit status of 0 alone does not show that the lab asked for is what ran.
function checkReport(lab, tmuxMode, reportPath) {
  if (!fs.existsSync(reportPath)) {
    return ['wrote no report'];
  }
  const reportText = fs.readFileSync(reportPath, 'utf8');
  if (reportText.trim() === '') {
    return ['wrote an empty report'];
  }
  const report = parseReportObject(reportText);
  if (report === null) {
    return ['wrote a report that is not a JSON object'];
  }
  const askedFor = { program: lab.name, tmuxConfig: tmuxMode, scenario: lab.ci.scenario };
  return Object.entries(askedFor)
    .filter(([fieldName, value]) => report[fieldName] !== value)
    .map(([fieldName, value]) =>
      `report has ${fieldName} ${JSON.stringify(report[fieldName])}, expected ${JSON.stringify(value)}`);
}

function compareWithBaseline(lab, configuration, reportPath, log) {
  const baselinePath = lab.baselineFor(configuration);
  if (baselinePath === null) {
    log(`${lab.name}: no baseline`);
    return [];
  }
  log(`${lab.name}: compared with ${baselinePath}`);
  const { diffs } = compareReportAgainstExpected(
    fs.readFileSync(reportPath, 'utf8'),
    fs.readFileSync(path.resolve(REPOSITORY_ROOT, baselinePath), 'utf8'),
  );
  return diffs.map((difference) => `differs from ${baselinePath}: ${difference}`);
}

async function runLab(lab, { tmuxMode, logDirectory, configuration, runProcess, log }) {
  const labLogDirectory = path.join(logDirectory, lab.name);
  const reportPath = path.join(labLogDirectory, 'report.json');
  fs.mkdirSync(labLogDirectory, { recursive: true });
  // A report left by an earlier run must not stand in for this one.
  fs.rmSync(reportPath, { force: true });
  const exitStatus = await runProcess({ lab, tmuxMode, labLogDirectory, reportPath });
  if (exitStatus !== 0) {
    return [`exited with status ${exitStatus}`];
  }
  const reportProblems = checkReport(lab, tmuxMode, reportPath);
  return reportProblems.length > 0
    ? reportProblems
    : compareWithBaseline(lab, configuration, reportPath, log);
}

/**
 * Runs the `ci` entry of every laboratory that applies to this platform, one
 * after another, keeping each log and report and comparing recorded baselines.
 * Returns `[{ name, problems }]`, one entry per lab. A lab that throws is a
 * problem of that lab, and the rest still run.
 */
export async function runLabs({
  labs, tmuxMode, logDirectory, configuration = createConfiguration(tmuxMode),
  runProcess = runLabProcess, log = () => {},
}) {
  const results = [];
  for (const lab of labs) {
    const skipReason = buildSkipReason(lab, configuration);
    if (skipReason !== null) {
      log(`==> skipped ${lab.name}: ${skipReason}`);
      continue;
    }
    log(`==> ${lab.name} ${lab.ci.scenario} (${configuration.platform}, tmux ${configuration.tmux})`);
    const problems = await runLab(lab, { tmuxMode, logDirectory, configuration, runProcess, log })
      .catch((error) => [error.message]);
    results.push({ name: lab.name, problems });
  }
  return results;
}

/** Runs the command line and returns its exit status (`0`, `1` or `2`). */
export async function runLabsCli({
  argv = process.argv.slice(2), stdout = process.stdout, stderr = process.stderr, labs = null, runProcess,
} = {}) {
  const theme = createCliTheme(stderr);
  const log = (line) => stderr.write(`${line}\n`);
  if (hasHelpFlagBeforeDoubleDash(argv)) {
    stdout.write(HELP_TEXT);
    return 0;
  }
  try {
    const { tmuxMode, logDirectory } = parseRunLabsArgs(argv);
    const results = await runLabs({ labs: labs ?? (await loadLabs()), tmuxMode, logDirectory, runProcess, log });
    if (results.length === 0) {
      throw new Error('No lab applies to this platform and configuration.');
    }
    results.forEach(({ name, problems }) => {
      const isPassed = problems.length === 0;
      log(`${isPassed ? theme.success : theme.error}${isPassed ? '\u2705' : '\u274c'} ${name}${theme.reset}`);
      problems.forEach((problem) => log(`  ${problem}`));
    });
    return results.every(({ problems }) => problems.length === 0) ? 0 : 1;
  } catch (caughtError) {
    writeErrorWithHint(
      theme, 'run_labs.mjs', caughtError.message, caughtError.recoveryHint ?? 'Read the output above.', stderr,
    );
    return caughtError instanceof CliUsageError ? 2 : 1;
  }
}

if (isDirectCliExecution(MODULE_FILE_PATH)) {
  process.exitCode = await runLabsCli();
}
