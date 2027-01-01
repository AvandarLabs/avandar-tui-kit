/**
 * The terminal laboratory's runs and checks as a command, for a driver that is
 * not written in JavaScript.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { checkRun } from './checks.mjs';
import { listRuns, SCENARIO_SUMMARIES, STEPS_AFTER_EXIT } from './runs.mjs';

const HELP_TEXT = `Usage:
  node cli.mjs runs <scenario> <configuration-json>
  node cli.mjs check <scenario> <evidence-file>

Commands:
  runs    Print the scenario's runs, and the steps after each, as one JSON object
  check   Exit 0 when the evidence of one run holds, and 1 with the reason when not

The configuration has 'terminal', 'platform', 'tmux' and 'measured', the answers
that terminal was measured to give. The evidence file has 'run', 'records',
'looks', 'exitCode', 'configuration' and 'measured'.
`;

/** Runs one command and returns its exit code. */
export function runTermLabCli(argv, { stdout = process.stdout, stderr = process.stderr } = {}) {
  const [command, scenarioName, configurationJsonOrEvidencePath] = argv;
  if (command === '--help') {
    stdout.write(HELP_TEXT);
    return 0;
  }
  if (!['runs', 'check'].includes(command) || !Object.hasOwn(SCENARIO_SUMMARIES, scenarioName ?? '') || !configurationJsonOrEvidencePath) {
    stderr.write(`\u274c cli.mjs: missing or unknown arguments.\n${HELP_TEXT}`);
    return 2;
  }
  if (command === 'runs') {
    const { measured, ...configuration } = JSON.parse(configurationJsonOrEvidencePath);
    const runs = listRuns(scenarioName, configuration, measured);
    stdout.write(`${JSON.stringify({ runs, stepsAfterExit: STEPS_AFTER_EXIT })}\n`);
    return 0;
  }
  const { run, ...evidence } = JSON.parse(fs.readFileSync(configurationJsonOrEvidencePath, 'utf8'));
  try {
    checkRun(scenarioName, run, evidence);
    return 0;
  } catch (error) {
    stderr.write(`${error.message}\n`);
    return 1;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = runTermLabCli(process.argv.slice(2));
}
