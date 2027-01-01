/**
 * `--help` text of the xterm.js and tmux harness, listing every lab it found.
 */

import { PLATFORM_NAMES, TMUX_CONFIGURATIONS } from './lab_registry.mjs';

const NAME_COLUMN_WIDTH = 22;

function buildHelpRow(theme, name, description, indent = '  ') {
  return `${indent}${theme.accent}${name}${theme.reset}${' '.repeat(Math.max(1, NAME_COLUMN_WIDTH - indent.length + 2 - name.length))}${description}`;
}

function buildLimitsNote(scenario) {
  const limits = [
    [scenario.platforms, PLATFORM_NAMES, ''],
    [scenario.tmux, TMUX_CONFIGURATIONS, 'tmux '],
  ].flatMap(([names, everyName, label]) =>
    names.length < everyName.length ? [`${label}${names.join(', ')}`] : []);
  return limits.length > 0 ? ` (only ${limits.join('; ')})` : '';
}

function buildLabHelpLines(theme, lab) {
  return [
    '',
    `  ${theme.bold}${lab.name}${theme.reset}: ${lab.summary} (default: '${lab.defaultScenario}')`,
    ...Object.entries(lab.scenarios).map(([scenarioName, scenario]) =>
      buildHelpRow(theme, scenarioName, `${scenario.summary}${buildLimitsNote(scenario)}`, '    ')),
  ];
}

function createModeHelp(isTmux) {
  return isTmux
    ? {
        commands: ['just xterm-tmux', './rig/xterm/run-tmux.sh'],
        configuration: '<stock|full> ',
        purpose:
          '  Build a workspace example binary and run it inside a private tmux server attached to headless xterm.js 6.0.0 (Layer 4).',
      }
    : {
        commands: ['just xterm', './rig/xterm/run.sh'],
        configuration: '',
        purpose:
          '  Build a workspace example binary and run it inside headless Playwright Chromium xterm.js 6.0.0 (Layer 3).',
      };
}

function buildExampleLines([justCommand, scriptPath], isTmux, labs) {
  return labs.flatMap((lab) => {
    const [firstScenario] = Object.keys(lab.scenarios);
    const configuration = isTmux ? 'full ' : '';
    return [
      `  ${justCommand} ${configuration}${lab.name}`,
      `  ${scriptPath} ${configuration}${lab.name} ${firstScenario} --timeout-ms 25000`,
    ];
  });
}

/**
 * Formats structured `--help` text for the direct xterm.js or tmux harness CLI
 * over `labs`, returning the text written to stdout or before usage errors.
 */
export function buildHarnessHelpText(theme, labs, { isTmux = false } = {}) {
  const { commands, configuration, purpose } = createModeHelp(isTmux);
  const heading = (title) => `${theme.heading}${title}:${theme.reset}`;
  return [
    heading('Usage'),
    ...commands.map((command) =>
      `  ${theme.bold}${command}${theme.reset} ${configuration}<program> [scenario] [--timeout-ms <ms>] [-- extra_args...]`),
    '', heading('Purpose'), purpose,
    '', heading('Arguments'),
    ...(isTmux
      ? [buildHelpRow(theme, '<stock|full>', 'Private tmux config profile (rig/tmux/stock.conf or rig/tmux/full.conf)')]
      : []),
    buildHelpRow(theme, '<program>', 'A lab listed below, or any other Cargo example of the workspace'),
    buildHelpRow(theme, '[scenario]', "Scenario name (default: the lab's own, 'passthrough' for a program with no lab)"),
    '', heading('Scenarios'),
    buildHelpRow(theme, 'all', 'Run every scenario of a lab that applies here, one after another'),
    buildHelpRow(theme, 'passthrough', 'Run any <program> with --log managed by the harness'),
    ...labs.flatMap((lab) => buildLabHelpLines(theme, lab)),
    '', heading('Options'),
    buildHelpRow(theme, '-h, --help', 'Show this help text on stdout and exit 0'),
    buildHelpRow(theme, '--timeout-ms <ms>', "Bounded per-condition timeout in milliseconds (default: the lab's own)"),
    buildHelpRow(theme, '--', 'Forward all remaining arguments verbatim to <program>'),
    `  ${theme.muted}(Note: --log <path> is managed automatically by the harness and must not be passed manually.)${theme.reset}`,
    '', heading('Streams'),
    '  stdout                 Single machine-parseable JSON report object',
    '  stderr                 Build/scenario progress, warnings, errors, and final status summary',
    '', heading('Examples'),
    ...buildExampleLines(commands, isTmux, labs),
  ].join('\n');
}
