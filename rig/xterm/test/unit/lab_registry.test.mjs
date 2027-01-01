import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import {
  canRunScenario,
  createConfiguration,
  findLab,
  LabFileError,
  listScenariosInAll,
  loadLabs,
} from '../../src/lab_registry.mjs';
import { createSampleLab, createSampleScenario } from '../fixtures/sample_lab.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

const VALID_LAB_SOURCE = `export default {
  package: 'sample-package', features: ['extra'], summary: 'A sample lab',
  defaultScenario: 'first', timeoutMs: 5000,
  scenarios: {
    first: { summary: 'First', isInAll: true, tmux: ['none'], platforms: ['linux'], run: () => {} },
  },
  ci: { scenario: 'all', tmux: ['none'] },
};
`;

async function withLabFiles(files, callback) {
  await withTempDirectory('tuikit-labs-', async (directory) => {
    for (const [fileName, source] of Object.entries(files)) {
      const filePath = path.join(directory, fileName);
      fs.mkdirSync(path.dirname(filePath), { recursive: true });
      fs.writeFileSync(filePath, source, 'utf8');
    }
    await callback(directory);
  });
}

test('loadLabs returns each descriptor by file name, sorted, and ignores subdirectories', async () => {
  const files = {
    'second_lab.mjs': VALID_LAB_SOURCE,
    'first_lab.mjs': VALID_LAB_SOURCE,
    'notes.txt': 'not a lab',
    'support/helper.mjs': 'throw new Error("a helper is not a lab");',
    'first_lab/scenarios.mjs': 'throw new Error("a scenario file is not a lab");',
  };
  await withLabFiles(files, async (directory) => {
    const labs = await loadLabs(directory);
    assert.deepEqual(labs.map((lab) => lab.name), ['first_lab', 'second_lab']);
    assert.equal(findLab(labs, 'second_lab').timeoutMs, 5000);
    assert.equal(findLab(labs, 'support'), null);
    assert.equal(labs[0].baselineFor({ platform: 'linux', tmux: 'none' }), null);
  });
});

test('loadLabs names the file and the field of a descriptor it cannot use', async () => {
  const brokenSources = [
    ['package', VALID_LAB_SOURCE.replace("'sample-package'", '7')],
    ['features', VALID_LAB_SOURCE.replace("['extra']", "'extra'")],
    ['summary', VALID_LAB_SOURCE.replace("summary: 'A sample lab'", "summary: ''")],
    ['defaultScenario', VALID_LAB_SOURCE.replace("defaultScenario: 'first'", "defaultScenario: 'missing'")],
    ['timeoutMs', VALID_LAB_SOURCE.replace('5000', '-1')],
    ['scenarios', VALID_LAB_SOURCE.replace(/scenarios: \{[\s\S]*?\n {2}\},/, 'scenarios: {},')],
    ['scenarios.first.isInAll', VALID_LAB_SOURCE.replace('isInAll: true', 'isInAll: 1')],
    ['scenarios.first.tmux', VALID_LAB_SOURCE.replace("tmux: ['none'], platforms", "tmux: ['tiny'], platforms")],
    ['scenarios.first.platforms', VALID_LAB_SOURCE.replace("['linux']", '[]')],
    ['scenarios.first.run', VALID_LAB_SOURCE.replace('run: () => {}', "run: 'later'")],
    ['scenarios.platform', VALID_LAB_SOURCE.replace("first: {", 'platform: {').replaceAll("'first'", "'platform'")],
    ['scenarios.all', VALID_LAB_SOURCE.replace("first: {", 'all: {').replaceAll("'first'", "'all'")],
    ['ci.scenario', VALID_LAB_SOURCE.replace("ci: { scenario: 'all'", "ci: { scenario: 'missing'")],
    ['ci.tmux', VALID_LAB_SOURCE.replace("'all', tmux: ['none']", "'all', tmux: []")],
    ['timeout', VALID_LAB_SOURCE.replace('timeoutMs: 5000', 'timeoutMs: 5000, timeout: 1')],
    ['baselineFor', VALID_LAB_SOURCE.replace('timeoutMs: 5000', "timeoutMs: 5000, baselineFor: 'x.json'")],
    ['default', 'export const lab = {};\n'],
  ];
  for (const [fieldPath, source] of brokenSources) {
    assert.notEqual(source, VALID_LAB_SOURCE, `the case for ${fieldPath} must change the source`);
    await withLabFiles({ 'broken_lab.mjs': source }, async (directory) => {
      await assert.rejects(loadLabs(directory), (error) => {
        assert.ok(error instanceof LabFileError, `${fieldPath}: ${error.stack}`);
        assert.ok(error.message.startsWith(`Lab file 'broken_lab.mjs': field '${fieldPath}' `), error.message);
        assert.ok(error.recoveryHint.includes('broken_lab.mjs'));
        return true;
      });
    });
  }
});

function createLimitedLab() {
  return createSampleLab('sample_lab', {
    scenarios: {
      zulu: createSampleScenario(),
      alone: createSampleScenario({ isInAll: false }),
      unixOnly: createSampleScenario({ platforms: ['linux', 'macos'] }),
      alpha: createSampleScenario({ tmux: ['none'] }),
    },
  });
}

test('all lists what applies to a configuration in file order', () => {
  const lab = createLimitedLab();
  const listNames = (configuration) => listScenariosInAll(lab, configuration).map(([name]) => name);
  assert.deepEqual(listNames({ platform: 'linux', tmux: 'none' }), ['zulu', 'unixOnly', 'alpha']);
  assert.deepEqual(listNames({ platform: 'windows', tmux: 'full' }), ['zulu']);
});

test('canRunScenario judges a named scenario by its own limits, and all by what it would run', () => {
  const lab = createLimitedLab();
  assert.equal(canRunScenario(lab, 'alone', { platform: 'linux', tmux: 'full' }), true);
  assert.equal(canRunScenario(lab, 'alpha', { platform: 'linux', tmux: 'full' }), false);
  assert.equal(canRunScenario({ ...lab, scenarios: { alpha: lab.scenarios.alpha } }, 'all',
    { platform: 'linux', tmux: 'stock' }), false);
});

test('createConfiguration names platforms and tmux with the words of the descriptors', () => {
  assert.deepEqual(createConfiguration(null, 'darwin'), { platform: 'macos', tmux: 'none' });
  assert.deepEqual(createConfiguration('full', 'linux'), { platform: 'linux', tmux: 'full' });
  assert.deepEqual(createConfiguration(null, 'win32'), { platform: 'windows', tmux: 'none' });
});

test('the labs of this repository load and keep every scenario they had', async () => {
  const labs = await loadLabs();
  const probe = findLab(labs, 'capability_probe');
  assert.deepEqual(Object.keys(probe.scenarios), ['batch', 'osc52', 'interactive', 'panic']);
  assert.equal(probe.defaultScenario, 'all');
  for (const [platform, tmux, suffix] of [
    ['linux', 'none', 'linux'], ['linux', 'stock', 'tmux-stock-linux'], ['linux', 'full', 'tmux-full-linux'],
    ['macos', 'none', 'macos'], ['macos', 'stock', 'tmux-stock-macos'], ['macos', 'full', 'tmux-full-macos'],
    ['windows', 'none', 'windows'],
  ]) {
    assert.equal(probe.baselineFor({ platform, tmux }), `rig/expected/xterm-${suffix}.json`);
  }
  const mouse = findLab(labs, 'mouse_lab');
  assert.deepEqual(Object.keys(mouse.scenarios),
    ['mouse', ...Array.from({ length: 14 }, (_, index) => `x${index + 1}`)]);
  assert.deepEqual(probe.ci, { scenario: 'all', tmux: ['none', 'stock', 'full'] });
  assert.deepEqual(mouse.ci, { scenario: 'mouse', tmux: ['none', 'stock', 'full'] });
  assert.deepEqual([mouse.defaultScenario, mouse.package, mouse.features], ['mouse', 'ratatui-mouse', ['vt100']]);
});

test('loadLabs names a lab file that cannot be loaded and keeps what was thrown', async () => {
  const unloadableSources = [
    ['syntax error', 'export default {\n', (cause) => cause.name === 'SyntaxError'],
    ['missing import', "import './broken_lab/absent.mjs';\n", (cause) => cause.code === 'ERR_MODULE_NOT_FOUND'],
    ['thrown null', 'throw null;\n', (cause) => cause === null],
  ];
  for (const [caseName, source, isExpectedCause] of unloadableSources) {
    await withLabFiles({ 'broken_lab.mjs': source }, async (directory) => {
      await assert.rejects(loadLabs(directory), (error) => {
        assert.ok(error instanceof LabFileError, `${caseName}: ${error?.stack}`);
        assert.ok(error.message.startsWith("Lab file 'broken_lab.mjs' cannot be loaded: "), error.message);
        assert.ok(isExpectedCause(error.cause), `${caseName}: ${error.cause}`);
        assert.ok(error.recoveryHint.includes('broken_lab.mjs'));
        assert.ok(!/timeout/i.test(error.recoveryHint), error.recoveryHint);
        return true;
      });
    });
  }
});

test('loadLabs refuses a CI configuration that ci.scenario runs on no platform', async () => {
  const sources = [
    VALID_LAB_SOURCE.replace("'all', tmux: ['none']", "'all', tmux: ['none', 'full']"),
    VALID_LAB_SOURCE.replace("scenario: 'all', tmux: ['none']", "scenario: 'first', tmux: ['stock']"),
  ];
  for (const source of sources) {
    assert.notEqual(source, VALID_LAB_SOURCE);
    await withLabFiles({ 'broken_lab.mjs': source }, async (directory) => {
      await assert.rejects(loadLabs(directory), (error) => {
        assert.ok(error instanceof LabFileError, error.stack);
        assert.ok(error.message.startsWith("Lab file 'broken_lab.mjs': field 'ci.tmux' "), error.message);
        return true;
      });
    });
  }
});

test('loadLabs accepts a CI tmux configuration only where a CI job runs it', async () => {
  const cases = [
    ["['windows']", 'stock', false],
    ["['windows']", 'full', false],
    ["['windows']", 'none', true],
    ["['linux']", 'stock', true],
    ["['macos', 'windows']", 'full', true],
  ];
  for (const [platforms, tmux, isAccepted] of cases) {
    for (const scenario of ['first', 'all']) {
      const source = VALID_LAB_SOURCE
        .replace("tmux: ['none'], platforms: ['linux']", `tmux: ['${tmux}'], platforms: ${platforms}`)
        .replace("scenario: 'all', tmux: ['none']", `scenario: '${scenario}', tmux: ['${tmux}']`);
      await withLabFiles({ 'case_lab.mjs': source }, async (directory) => {
        const caseName = `${platforms} ${tmux} ${scenario}`;
        if (isAccepted) assert.equal((await loadLabs(directory)).length, 1, caseName);
        else await assert.rejects(loadLabs(directory), /field 'ci\.tmux' /, caseName);
      });
    }
  }
});
