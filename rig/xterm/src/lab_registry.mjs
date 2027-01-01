/**
 * Finds every laboratory from its descriptor file, `labs/<program>.mjs`, and
 * checks each field, so the harness, the other drivers and CI list no lab.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { isPlainObject } from './plain_object.mjs';

/** Directory whose `.mjs` files each describe one laboratory. */
export const LABS_DIRECTORY = path.join(path.dirname(fileURLToPath(import.meta.url)), 'labs');

/** tmux configurations a scenario can apply to; `none` is xterm.js alone. */
export const TMUX_CONFIGURATIONS = Object.freeze(['none', 'stock', 'full']);

/** Platform names a scenario can apply to. */
export const PLATFORM_NAMES = Object.freeze(['linux', 'macos', 'windows']);

/** Scenario names every program has, so no descriptor may define them. */
export const BUILT_IN_SCENARIOS = Object.freeze(['all', 'passthrough']);

// `all` puts each scenario's result beside these fields of the report.
const REPORT_FIELDS = Object.freeze(['layer', 'platform', 'arch', 'program', 'tmuxConfig', 'scenario']);
const LAB_FIELDS = Object.freeze([
  'package', 'features', 'summary', 'defaultScenario', 'timeoutMs', 'scenarios', 'ci', 'baselineFor',
]);
const SCENARIO_FIELDS = Object.freeze(['summary', 'isInAll', 'tmux', 'platforms', 'run']);

/** A descriptor file that cannot be used, naming the file and what is wrong. */
export class LabFileError extends Error {
  constructor(message, recoveryHint, options) {
    super(message, options);
    this.name = 'LabFileError';
    this.recoveryHint = recoveryHint;
  }
}

function createLabFieldError(filePath, fieldPath, problem) {
  return new LabFileError(
    `Lab file '${path.basename(filePath)}': field '${fieldPath}' ${problem}.`,
    `Correct '${fieldPath}' in '${filePath}'.`,
  );
}

// A module may throw anything, `null` included.
function createLabImportError(filePath, cause) {
  return new LabFileError(
    `Lab file '${path.basename(filePath)}' cannot be loaded: ${cause?.message ?? String(cause)}`,
    `Run 'node "${filePath}"' to see where loading it fails.`,
    { cause },
  );
}

function isText(value) {
  return typeof value === 'string' && value.length > 0;
}

function isTextList(value) {
  return Array.isArray(value) && value.every(isText);
}

/** Checks whether `value` is a non-empty list holding only `allowedValues`. */
export function isSubset(value, allowedValues) {
  return isTextList(value) && value.length > 0 && value.every((item) => allowedValues.includes(item));
}

function rejectUnknownFields(record, allowedFields, fieldPrefix, fail) {
  Object.keys(record)
    .filter((fieldName) => !allowedFields.includes(fieldName))
    .forEach((fieldName) => fail(`${fieldPrefix}${fieldName}`, 'is not a known field'));
}

function checkScenario(scenarioName, scenario, fail) {
  const prefix = `scenarios.${scenarioName}`;
  if ([...BUILT_IN_SCENARIOS, ...REPORT_FIELDS].includes(scenarioName)) fail(prefix, 'uses a reserved name');
  if (!isPlainObject(scenario)) fail(prefix, 'must be an object');
  rejectUnknownFields(scenario, SCENARIO_FIELDS, `${prefix}.`, fail);
  if (!isText(scenario.summary)) fail(`${prefix}.summary`, 'must be a non-empty string');
  if (typeof scenario.isInAll !== 'boolean') fail(`${prefix}.isInAll`, 'must be true or false');
  if (!isSubset(scenario.tmux, TMUX_CONFIGURATIONS)) {
    fail(`${prefix}.tmux`, `must list some of ${TMUX_CONFIGURATIONS.join(', ')}`);
  }
  if (!isSubset(scenario.platforms, PLATFORM_NAMES)) {
    fail(`${prefix}.platforms`, `must list some of ${PLATFORM_NAMES.join(', ')}`);
  }
  if (typeof scenario.run !== 'function') fail(`${prefix}.run`, 'must be a function');
}

function checkScenarioReference(scenarioName, scenarios, fieldPath, fail) {
  if (scenarioName !== 'all' && !Object.hasOwn(scenarios, scenarioName ?? '')) {
    fail(fieldPath, "must be 'all' or a key of 'scenarios'");
  }
}

// The platforms whose CI jobs run each tmux configuration; see ci.yml.
const CI_PLATFORMS = Object.freeze({
  none: PLATFORM_NAMES,
  stock: ['linux', 'macos'],
  full: ['linux', 'macos'],
});

// CI logs and skips a configuration its scenario cannot run in. One that no CI
// job can run must still fail validation, since skipping it fails nothing.
function checkCiConfigurations(descriptor, fail) {
  const { scenario, tmux: tmuxConfigurations } = descriptor.ci;
  tmuxConfigurations.forEach((tmux) => {
    const isRunnable = CI_PLATFORMS[tmux].some((platform) => canRunScenario(descriptor, scenario, { platform, tmux }));
    if (!isRunnable) fail('ci.tmux', `lists '${tmux}', where '${scenario}' runs in no CI job`);
  });
}

function checkDescriptor(descriptor, fail) {
  if (!isPlainObject(descriptor)) fail('default', 'must be an exported object');
  rejectUnknownFields(descriptor, LAB_FIELDS, '', fail);
  if (!isText(descriptor.package)) fail('package', 'must be a non-empty string');
  if (!isTextList(descriptor.features)) fail('features', 'must be a list of strings');
  if (!isText(descriptor.summary)) fail('summary', 'must be a non-empty string');
  if (!Number.isInteger(descriptor.timeoutMs) || descriptor.timeoutMs <= 0) {
    fail('timeoutMs', 'must be a positive integer');
  }
  if (!isPlainObject(descriptor.scenarios) || Object.keys(descriptor.scenarios).length === 0) {
    fail('scenarios', 'must have at least one scenario');
  }
  Object.entries(descriptor.scenarios)
    .forEach(([scenarioName, scenario]) => checkScenario(scenarioName, scenario, fail));
  checkScenarioReference(descriptor.defaultScenario, descriptor.scenarios, 'defaultScenario', fail);
  if (!isPlainObject(descriptor.ci)) fail('ci', 'must be an object');
  rejectUnknownFields(descriptor.ci, ['scenario', 'tmux'], 'ci.', fail);
  checkScenarioReference(descriptor.ci.scenario, descriptor.scenarios, 'ci.scenario', fail);
  if (!isSubset(descriptor.ci.tmux, TMUX_CONFIGURATIONS)) {
    fail('ci.tmux', `must list some of ${TMUX_CONFIGURATIONS.join(', ')}`);
  }
  checkCiConfigurations(descriptor, fail);
  if (descriptor.baselineFor !== undefined && typeof descriptor.baselineFor !== 'function') {
    fail('baselineFor', 'must be a function');
  }
}

async function readLabFile(filePath) {
  const fail = (fieldPath, problem) => {
    throw createLabFieldError(filePath, fieldPath, problem);
  };
  const module = await import(pathToFileURL(filePath).href).catch((cause) => {
    throw createLabImportError(filePath, cause);
  });
  const descriptor = module.default;
  checkDescriptor(descriptor, fail);
  return Object.freeze({
    ...descriptor,
    baselineFor: descriptor.baselineFor ?? (() => null),
    name: path.basename(filePath, '.mjs'),
  });
}

/** Lists the `.mjs` files directly inside a lab `directory`, sorted by name. */
export function listLabFileNames(directory) {
  return fs
    .readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith('.mjs'))
    .map((entry) => entry.name)
    .sort();
}

/**
 * Imports every `<program>.mjs` directly inside `directory`, checks it, and
 * returns the labs sorted by name. Subdirectories hold a lab's own scenario
 * files and the shared `support/`, and are not read as labs.
 */
export async function loadLabs(directory = LABS_DIRECTORY) {
  const fileNames = listLabFileNames(directory);
  const labs = [];
  for (const fileName of fileNames) labs.push(await readLabFile(path.join(directory, fileName)));
  return Object.freeze(labs);
}

/** Returns the lab for `programName`, or `null` for a program with no file. */
export function findLab(labs, programName) {
  return labs.find((lab) => lab.name === programName) ?? null;
}

/**
 * Names where a scenario runs: `{ platform, tmux }` with the registry's words.
 */
export function createConfiguration(tmuxMode = null, nodePlatform = process.platform) {
  const platform = { darwin: 'macos', win32: 'windows' }[nodePlatform] ?? 'linux';
  return Object.freeze({ platform, tmux: tmuxMode ?? 'none' });
}

/**
 * Checks whether `scenario` applies to a `{ platform, tmux }` configuration.
 */
export function isScenarioApplicable(scenario, { platform, tmux }) {
  return scenario.platforms.includes(platform) && scenario.tmux.includes(tmux);
}

/**
 * Lists the `[name, scenario]` pairs `all` runs in a configuration, in file
 * order.
 */
export function listScenariosInAll(lab, configuration) {
  return Object.entries(lab.scenarios).filter(
    ([, scenario]) => scenario.isInAll && isScenarioApplicable(scenario, configuration),
  );
}

/**
 * Checks whether `scenarioName`, or something `all` runs, applies to a
 * configuration.
 */
export function canRunScenario(lab, scenarioName, configuration) {
  return scenarioName === 'all'
    ? listScenariosInAll(lab, configuration).length > 0
    : isScenarioApplicable(lab.scenarios[scenarioName], configuration);
}
