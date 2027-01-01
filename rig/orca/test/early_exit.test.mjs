import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const skip = process.platform === 'win32';

for (const problem of ['missing manifest', 'invalid descriptor']) {
  test(`signal checks stop on ${problem}`, { skip }, (context) => {
    const copy = mkdtempSync(path.join(tmpdir(), 'runner-exit-'));
    context.after(() => rmSync(copy, { force: true, recursive: true }));
    ['rig/orca', 'rig/xterm/src'].forEach((part) => {
      cpSync(path.join(root, part), path.join(copy, part), { recursive: true });
    });
    if (problem === 'invalid descriptor') {
      cpSync(path.join(root, 'Cargo.toml'), path.join(copy, 'Cargo.toml'));
      writeFileSync(path.join(copy, 'rig/xterm/src/labs/unfinished.mjs'), 'export default {};');
    }
    const environment = { ...process.env };
    delete environment.NODE_TEST_CONTEXT;
    const result = spawnSync(process.execPath, ['rig/orca/test/signals.test.mjs'], {
      cwd: copy, env: environment, encoding: 'utf8', timeout: 10_000, killSignal: 'SIGKILL',
    });
    assert.ifError(result.error);
    assert.equal(result.status, 1);
    assert.match(result.stdout + result.stderr,
      problem === 'missing manifest' ? /Workspace Cargo.toml not found/ : /unfinished\.mjs/);
  });
}
