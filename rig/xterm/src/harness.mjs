/**
 * CLI entrypoint and shared runner building Cargo workspace examples, executing
 * headless xterm.js scenarios, and emitting structured JSON reports on stdout.
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { CliUsageError, parseHarnessArgs } from './args.mjs';
import { buildHarnessHelpText } from './harness_help.mjs';
import { findLab, loadLabs } from './lab_registry.mjs';
import { archiveHarnessError, archiveHarnessReport, createLifecycleDiagnostics } from './log_archive.mjs';
import { runScenario } from './scenario_runner.mjs';
import { REPOSITORY_ROOT } from './repository_root.mjs';

const MODULE_FILE_PATH = fileURLToPath(import.meta.url);
const MODULE_DIRECTORY = path.dirname(MODULE_FILE_PATH);
/** Program names a driver builds: a Cargo example name, with no path in it. */
export const VALID_PROGRAM_NAME_PATTERN = /^[A-Za-z0-9_-]+$/;

/**
 * Builds semantic ANSI escape tokens for `stream`, returning empty strings when
 * `NO_COLOR`, `TERM=dumb`, or a non-TTY stream is detected.
 */
export function createCliTheme(stream, env = process.env) {
  const isPlain = !stream?.isTTY || Boolean(env.NO_COLOR) || env.TERM === 'dumb';
  if (isPlain) {
    return {
      reset: '',
      bold: '',
      heading: '',
      accent: '',
      muted: '',
      success: '',
      warn: '',
      error: '',
    };
  }
  return {
    reset: '\x1b[0m',
    bold: '\x1b[1m',
    heading: '\x1b[1;36m',
    accent: '\x1b[36m',
    muted: '\x1b[2m',
    success: '\x1b[32m',
    warn: '\x1b[33m',
    error: '\x1b[31m',
  };
}

function logProgress(theme, messageText) {
  process.stderr.write(`${theme.accent}==>${theme.reset} ${messageText}\n`);
}

function logSuccess(theme, messageText) {
  process.stderr.write(`${theme.success}\u2705 ${messageText}${theme.reset}\n`);
}

/**
 * Writes a failure and how to recover from it, in two lines. Every rig command
 * line reports its errors this way.
 */
export function writeErrorWithHint(theme, scriptName, errorMessage, recoveryHint, stream = process.stderr) {
  stream.write(`${theme.error}\u274c ${scriptName}: ${errorMessage}${theme.reset}\n`);
  stream.write(`  ${theme.warn}\u26a0\ufe0f ${recoveryHint}${theme.reset}\n`);
}

function validateProgramAndExtraArgs(parsedArgs) {
  if (!VALID_PROGRAM_NAME_PATTERN.test(parsedArgs.program)) {
    throw new CliUsageError(
      `Invalid <program> name '${parsedArgs.program}'.`,
      'Pass a valid Cargo example binary name: letters, digits, dashes and underscores.',
    );
  }
  const hasManualLogFlag = parsedArgs.extraArgs.some(
    (argItem) => argItem === '--log' || argItem.startsWith('--log='),
  );
  if (hasManualLogFlag) {
    throw new CliUsageError(
      "Do not pass '--log' manually; the harness manages temporary JSONL log files automatically.",
      "Omit '--log' and read the structured JSON report from stdout instead.",
    );
  }
}

/**
 * Returns the smallest Cargo command that builds an example: the lab's package
 * and features, or the whole workspace for a program with no lab (`null`).
 */
export function buildCargoExampleArgs(programName, manifestPath, lab) {
  const selection = lab === null ? ['--workspace'] : ['-p', lab.package];
  const features = lab === null || lab.features.length === 0 ? [] : ['--features', lab.features.join(',')];
  return ['build', '--manifest-path', manifestPath, ...selection, '--example', programName, ...features];
}

function invokeCargoExampleBuild(programName, lab, stderrTheme) {
  const manifestPath = path.join(REPOSITORY_ROOT, 'Cargo.toml');
  logProgress(stderrTheme, `Building workspace example '${programName}'...`);
  const buildOutcome = spawnSync(
    'cargo',
    buildCargoExampleArgs(programName, manifestPath, lab),
    {
      stdio: ['ignore', 'ignore', 'inherit'],
      // Apply the stderr plain-output policy even when CI forces Cargo color.
      env: stderrTheme.reset ? process.env : { ...process.env, CARGO_TERM_COLOR: 'never' },
    },
  );
  if (buildOutcome.error) {
    const cargoMissing = new Error(`Failed to invoke cargo: ${buildOutcome.error.message}`);
    cargoMissing.recoveryHint = 'Install Rust via rustup and ensure cargo is available in PATH.';
    throw cargoMissing;
  }
  if (buildOutcome.status !== 0) {
    const buildFailed = new Error(`Cargo failed to build example '${programName}'.`);
    buildFailed.recoveryHint =
      `Check that '${programName}' is an example of the workspace and fix any compile errors above.`;
    throw buildFailed;
  }
}

function ensureCompiledProgramBinary(programName, lab, stderrTheme) {
  const overrideBinary = process.env.RIG_XTERM_PROGRAM_BIN ?? '';
  if (overrideBinary.length > 0) {
    const overrideBinaryPath = path.resolve(overrideBinary);
    if (!fs.existsSync(overrideBinaryPath)) {
      const missingError = new Error(
        `RIG_XTERM_PROGRAM_BIN does not exist at '${overrideBinaryPath}'.`,
      );
      missingError.recoveryHint =
        'Unset RIG_XTERM_PROGRAM_BIN or point it to an executable binary.';
      throw missingError;
    }
    return overrideBinaryPath;
  }
  invokeCargoExampleBuild(programName, lab, stderrTheme);
  const targetDirectory = process.env.CARGO_TARGET_DIR
    ? path.resolve(process.env.CARGO_TARGET_DIR)
    : path.join(REPOSITORY_ROOT, 'target');
  const executableName = process.platform === 'win32' ? `${programName}.exe` : programName;
  const binaryPath = path.join(targetDirectory, 'debug', 'examples', executableName);
  if (!fs.existsSync(binaryPath)) {
    const missingBinary = new Error(`Compiled example binary was not found at '${binaryPath}'.`);
    missingBinary.recoveryHint = `Verify '${programName}' is declared as a Cargo workspace example.`;
    throw missingBinary;
  }
  return binaryPath;
}

function handleCliFailure(caughtError, { stderrTheme, scriptName, isTmux, labs }) {
  if (caughtError instanceof CliUsageError) {
    const helpBlock = buildHarnessHelpText(stderrTheme, labs, { isTmux });
    process.stderr.write(`${helpBlock}\n\n`);
    writeErrorWithHint(stderrTheme, scriptName, caughtError.message, caughtError.recoveryHint);
    return 2;
  }
  const fallbackHint =
    caughtError?.recoveryHint ??
    `Re-run with a larger '--timeout-ms' or inspect stderr diagnostics above.`;
  writeErrorWithHint(
    stderrTheme,
    scriptName,
    caughtError?.message ?? String(caughtError),
    fallbackHint,
  );
  return 1;
}

async function executeAndArchiveScenario({
  parsedArgs,
  lab,
  programPath,
  createSession,
  readTmuxBuffer,
  diagnostics,
}) {
  try {
    const report = await diagnostics.run('scenario-loop', () => runScenario(parsedArgs.scenario, {
      program: parsedArgs.program,
      programPath,
      extraArgs: parsedArgs.extraArgs,
      timeoutMs: parsedArgs.timeoutMs,
      tmuxMode: parsedArgs.tmuxConfig,
      createSession,
      readTmuxBuffer,
      diagnostics,
    }, lab));
    diagnostics.runSync('report-archive', () => archiveHarnessReport({ report, parsedArgs }));
    return report;
  } catch (scenarioError) {
    try {
      archiveHarnessError({ error: scenarioError, parsedArgs });
    } catch {
      // Preserve the primary scenario failure if error-report archiving fails.
    }
    throw scenarioError;
  }
}

function createHarnessDiagnostics(parsedArgs, observeProcessLifecycle) {
  const diagnostics = createLifecycleDiagnostics({ labels: {
    program: parsedArgs.program, scenario: parsedArgs.scenario, tmuxMode: parsedArgs.tmuxConfig,
  } });
  if (observeProcessLifecycle && diagnostics.filePath !== null) {
    process.once('beforeExit', (code) => diagnostics.record('process-before-exit', 'return', { code }));
    process.once('exit', (code) => diagnostics.record('process-exit', 'return', { code }));
  }
  return diagnostics;
}

function announceScenario(theme, { scenario, program }, layerNumber, modeSuffix) {
  logProgress(theme, `Running Layer ${layerNumber} xterm.js scenario '${scenario}' for '${program}'${modeSuffix}...`);
}

/**
 * Parses CLI flags, builds `<program>`, executes the requested scenario, writes
 * the JSON report to `stdout`, and returns the numeric CLI exit status.
 */
export async function runHarnessCliMain({
  argv = process.argv.slice(2),
  scriptName = 'run.sh',
  requireTmuxConfig = false,
  observeProcessLifecycle = false,
  createSession,
  readTmuxBuffer,
} = {}) {
  const stdoutTheme = createCliTheme(process.stdout);
  const stderrTheme = createCliTheme(process.stderr);
  let labs = [];
  try {
    labs = await loadLabs();
    const parsedArgs = parseHarnessArgs(argv, labs, { requireTmuxConfig });
    if (parsedArgs.isHelp) {
      process.stdout.write(`${buildHarnessHelpText(stdoutTheme, labs, { isTmux: requireTmuxConfig })}\n`);
      return 0;
    }
    validateProgramAndExtraArgs(parsedArgs);
    const lab = findLab(labs, parsedArgs.program);
    const diagnostics = createHarnessDiagnostics(parsedArgs, observeProcessLifecycle);
    const programPath = diagnostics.runSync('build', () => ensureCompiledProgramBinary(parsedArgs.program, lab, stderrTheme));
    const layerNumber = parsedArgs.tmuxConfig === null ? 3 : 4;
    const modeSuffix = parsedArgs.tmuxConfig ? ` [tmux=${parsedArgs.tmuxConfig}]` : '';
    announceScenario(stderrTheme, parsedArgs, layerNumber, modeSuffix);
    const report = await executeAndArchiveScenario({
      parsedArgs,
      lab,
      programPath,
      createSession,
      readTmuxBuffer,
      diagnostics,
    });
    diagnostics.runSync('report-stdout', () => process.stdout.write(`${JSON.stringify(report)}\n`));
    logSuccess(
      stderrTheme,
      `Completed '${parsedArgs.program}' (${parsedArgs.scenario})${modeSuffix} in headless xterm.js.`,
    );
    return 0;
  } catch (caughtError) {
    return handleCliFailure(caughtError, { stderrTheme, scriptName, isTmux: requireTmuxConfig, labs });
  }
}

function canonicalizeExistingPath(targetPath) {
  if (!targetPath) {
    return '';
  }
  const absolutePath = path.resolve(targetPath);
  const readRealPath = fs.realpathSync.native ?? fs.realpathSync;
  try {
    return readRealPath(absolutePath);
  } catch {
    return absolutePath;
  }
}

/**
 * Checks whether Node was invoked directly on `moduleFilePath` (following
 * symlinks) rather than importing the module from a test or peer script.
 */
export function isDirectCliExecution(moduleFilePath, entryPath = process.argv[1]) {
  return (
    Boolean(entryPath) &&
    canonicalizeExistingPath(entryPath) === canonicalizeExistingPath(moduleFilePath)
  );
}

if (isDirectCliExecution(MODULE_FILE_PATH)) {
  const exitStatus = await runHarnessCliMain({ observeProcessLifecycle: true });
  process.exitCode = exitStatus;
}
