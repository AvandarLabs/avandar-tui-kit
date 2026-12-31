/**
 * Pure CLI argument parser for the headless xterm.js and tmux harness runners,
 * validating configuration profiles, scenarios, timeouts, and `--` passthrough
 * against the labs the registry found.
 */

import { canRunScenario, createConfiguration, findLab } from './lab_registry.mjs';

/**
 * Allowed private tmux configuration names accepted by the tmux harness CLI
 * (`'stock'` empty baseline or `'full'` capability-enabled profile).
 */
export const VALID_TMUX_CONFIGS = Object.freeze(['stock', 'full']);

/**
 * Bounded per-condition timeout in milliseconds for a program with no lab file.
 * A lab names its own, and `--timeout-ms` overrides both.
 */
export const DEFAULT_TIMEOUT_MS = 20000;

const POSITIVE_INTEGER_PATTERN = /^[1-9][0-9]*$/;

/**
 * Typed CLI usage error carrying an actionable `recoveryHint` string so CLI
 * entrypoints can format usage diagnostics and exit with code `2`.
 */
export class CliUsageError extends Error {
  constructor(message, recoveryHint) {
    super(message);
    this.name = 'CliUsageError';
    this.recoveryHint = recoveryHint;
  }
}

/**
 * Checks whether `-h` or `--help` appears before `--` in `argv`, returning a
 * boolean so CLI entrypoints can short-circuit validation and print help text.
 */
export function hasHelpFlagBeforeDoubleDash(argv) {
  const firstMatch = argv.find(
    (token) => token === '--' || token === '-h' || token === '--help',
  );
  return firstMatch === '-h' || firstMatch === '--help';
}

function parsePositiveTimeoutMs(rawTimeoutValue) {
  if (typeof rawTimeoutValue !== 'string' || !POSITIVE_INTEGER_PATTERN.test(rawTimeoutValue)) {
    throw new CliUsageError(
      `Option '--timeout-ms' requires a positive integer in milliseconds, got '${rawTimeoutValue ?? ''}'.`,
      'Pass a positive integer, for example: --timeout-ms 20000',
    );
  }
  return Number.parseInt(rawTimeoutValue, 10);
}

function splitTokensAndOptions(argv) {
  const doubleDashIndex = argv.indexOf('--');
  const preDashArgs = doubleDashIndex === -1 ? argv : argv.slice(0, doubleDashIndex);
  const extraArgs = doubleDashIndex === -1 ? [] : argv.slice(doubleDashIndex + 1);
  const initialState = {
    positionalArgs: [],
    timeoutMs: null,
    shouldSkipNext: false,
  };
  const finalState = preDashArgs.reduce((state, token, argIndex) => {
    if (state.shouldSkipNext) {
      return { ...state, shouldSkipNext: false };
    }
    if (token === '--timeout-ms') {
      if (argIndex + 1 >= preDashArgs.length) {
        throw new CliUsageError(
          "Option '--timeout-ms' is missing its millisecond value.",
          'Pass a positive integer after --timeout-ms, for example: --timeout-ms 20000',
        );
      }
      return {
        ...state,
        timeoutMs: parsePositiveTimeoutMs(preDashArgs[argIndex + 1]),
        shouldSkipNext: true,
      };
    }
    if (token.startsWith('--timeout-ms=')) {
      return {
        ...state,
        timeoutMs: parsePositiveTimeoutMs(token.slice('--timeout-ms='.length)),
      };
    }
    if (token.startsWith('-')) {
      throw new CliUsageError(
        `Unknown harness option '${token}'.`,
        "Run with '--help' to see harness options, or place '--' before flags meant for <program>.",
      );
    }
    return { ...state, positionalArgs: [...state.positionalArgs, token] };
  }, initialState);

  return {
    positionalArgs: finalState.positionalArgs,
    extraArgs,
    timeoutMs: finalState.timeoutMs,
  };
}

function consumeTmuxConfigArg(positionalArgs, shouldRequireTmuxConfig) {
  if (!shouldRequireTmuxConfig) {
    return { tmuxConfig: null, nextIndex: 0 };
  }
  const tmuxConfig = positionalArgs[0] ?? '';
  if (!VALID_TMUX_CONFIGS.includes(tmuxConfig)) {
    throw new CliUsageError(
      tmuxConfig.length === 0
        ? "Missing required <config> argument ('stock' or 'full')."
        : `Invalid tmux config '${tmuxConfig}'; expected 'stock' or 'full'.`,
      'Usage: just xterm-tmux <stock|full> <program> [scenario] [-- extra_args...]',
    );
  }
  return { tmuxConfig, nextIndex: 1 };
}

function selectScenario(lab, program, explicitScenario, configuration) {
  const scenario = explicitScenario ?? lab?.defaultScenario ?? 'passthrough';
  if (scenario === 'passthrough') {
    return scenario;
  }
  if (lab === null) {
    throw new CliUsageError(
      `Scenario '${scenario}' needs a lab, and '${program}' has no lab file.`,
      `Omit the scenario to run '${program}' as it is, or add 'rig/xterm/src/labs/${program}.mjs'.`,
    );
  }
  const scenarioNames = ['all', ...Object.keys(lab.scenarios), 'passthrough'];
  if (!scenarioNames.includes(scenario)) {
    throw new CliUsageError(
      `Invalid scenario '${scenario}' for '${program}'.`,
      `Expected one of: ${scenarioNames.join(', ')}.`,
    );
  }
  if (!canRunScenario(lab, scenario, configuration)) {
    throw new CliUsageError(
      `Scenario '${scenario}' of '${program}' does not apply to ${configuration.platform} with tmux '${configuration.tmux}'.`,
      "Run with '--help' to see where each scenario applies.",
    );
  }
  return scenario;
}

function validatePositionals(positionalArgs, labs, shouldRequireTmuxConfig) {
  const { tmuxConfig, nextIndex } = consumeTmuxConfigArg(positionalArgs, shouldRequireTmuxConfig);
  const program = positionalArgs[nextIndex] ?? '';
  if (program.length === 0) {
    throw new CliUsageError(
      'Missing required <program> argument.',
      shouldRequireTmuxConfig
        ? 'Usage: just xterm-tmux <stock|full> <program> [scenario]'
        : 'Usage: just xterm <program> [scenario]',
    );
  }

  const lab = findLab(labs, program);
  const explicitScenario = positionalArgs[nextIndex + 1] ?? null;
  const scenario = selectScenario(lab, program, explicitScenario, createConfiguration(tmuxConfig));
  const trailingIndex = explicitScenario === null ? nextIndex + 1 : nextIndex + 2;
  if (trailingIndex < positionalArgs.length) {
    throw new CliUsageError(
      `Unexpected positional argument '${positionalArgs[trailingIndex]}'.`,
      "Use '--' before forwarding extra arguments to <program>.",
    );
  }

  return { tmuxConfig, program, scenario, labTimeoutMs: lab?.timeoutMs ?? DEFAULT_TIMEOUT_MS };
}

/**
 * Parses CLI tokens for the direct xterm.js runner (`requireTmuxConfig: false`)
 * or tmux runner (`requireTmuxConfig: true`), returning normalized `{ isHelp,
 * tmuxConfig, program, scenario, timeoutMs, extraArgs }` or throwing
 * `CliUsageError`. Scenario names and defaults come from `labs`.
 */
export function parseHarnessArgs(argv, labs, { requireTmuxConfig = false } = {}) {
  if (!Array.isArray(argv)) {
    throw new CliUsageError(
      'Expected an array of CLI argument strings.',
      'Pass process.argv.slice(2) to parseHarnessArgs.',
    );
  }
  if (hasHelpFlagBeforeDoubleDash(argv)) {
    return {
      isHelp: true,
      tmuxConfig: null,
      program: null,
      scenario: null,
      timeoutMs: DEFAULT_TIMEOUT_MS,
      extraArgs: [],
    };
  }
  const { positionalArgs, extraArgs, timeoutMs } = splitTokensAndOptions(argv);
  const { tmuxConfig, program, scenario, labTimeoutMs } = validatePositionals(
    positionalArgs,
    labs,
    Boolean(requireTmuxConfig),
  );
  return {
    isHelp: false, tmuxConfig, program, scenario, timeoutMs: timeoutMs ?? labTimeoutMs, extraArgs,
  };
}
