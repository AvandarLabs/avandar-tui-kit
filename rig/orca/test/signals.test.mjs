import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { chmodSync, closeSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync, watch, writeFileSync, writeSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const RUN_SCRIPT = fileURLToPath(new URL('../run.sh', import.meta.url));
const skip = process.platform === 'win32' && 'Windows has no POSIX signals, process groups or FIFOs';

// Holds the call named by HELD_CALL until the test writes to the 'release'
// FIFO.
const MOCK_ORCA = `#!/usr/bin/env bash
printf '%s\\n' "$*" >> "$MOCK_DIRECTORY/calls"
if [ "$2" = "$HELD_CALL" ]; then
  printf 'started\\n' > "$MOCK_DIRECTORY/started"
  read -r _ < "$MOCK_DIRECTORY/release"
fi
case "$2" in
  create) printf '{"ok":true,"result":{"terminal":{"handle":"term_mock_123"}}}\\n' ;;
  *) printf '{"ok":true,"result":{}}\\n' ;;
esac
`;

function writeExecutable(filePath, contents) {
  mkdirSync(path.dirname(filePath), { recursive: true });
  writeFileSync(filePath, contents);
  chmodSync(filePath, 0o755);
}

function startHeldRun(context, heldCall) {
  const directory = mkdtempSync(path.join(tmpdir(), 'orca-signal-test-'));
  writeExecutable(path.join(directory, 'bin', 'orca'), MOCK_ORCA);
  writeExecutable(path.join(directory, 'bin', 'cargo'), '#!/usr/bin/env bash\n');
  writeExecutable(path.join(directory, 'target', 'debug', 'examples', 'capability_probe'), '#!/usr/bin/env bash\n');
  assert.equal(spawnSync('mkfifo', [path.join(directory, 'release')]).status, 0);
  // Opened for both ends, so writing never blocks, whether or not the mock
  // still reads.
  const release = openSync(path.join(directory, 'release'), 'r+');
  const environment = {
    ...process.env, PATH: `${path.join(directory, 'bin')}:${process.env.PATH}`, TMPDIR: directory,
    CARGO_TARGET_DIR: path.join(directory, 'target'), MOCK_DIRECTORY: directory, HELD_CALL: heldCall,
  };
  delete environment.ORCA_CLI_COMMAND;
  delete environment.ORCA_DEV_REPO_ROOT;
  // A process group of its own, as a shell gives a command it runs.
  const child = spawn(RUN_SCRIPT, ['capability_probe', '--timeout-ms', '600000'],
    { env: environment, detached: true, stdio: ['ignore', 'ignore', 'pipe'] });
  const run = { child, directory, stderrText: '' };
  run.closed = new Promise((resolve) => child.on('close', resolve));
  run.reported = (pattern) => new Promise((resolve) => {
    const resolveIfReported = () => { if (pattern.test(run.stderrText)) resolve(); };
    child.stderr.on('data', resolveIfReported);
    child.on('close', resolve);
    resolveIfReported();
  });
  child.stderr.on('data', (chunk) => { run.stderrText += chunk; });
  run.release = () => writeSync(release, 'go\n');
  context.after(() => {
    try {
      process.kill(-child.pid, 'SIGKILL');
    } catch {
      // Nothing is left of the group.
    }
    closeSync(release);
    rmSync(directory, { recursive: true, force: true });
  });
  return run;
}

// Resolves when the mock has written `started`, and rejects when the runner
// stops first.
function waitForHeldCall(run, context) {
  return new Promise((resolve, reject) => {
    const marker = path.join(run.directory, 'started');
    const check = () => {
      if (existsSync(marker)) {
        watcher.close();
        resolve();
      }
    };
    const watcher = watch(run.directory, check);
    context.after(() => watcher.close());
    watcher.once('error', reject);
    run.child.once('error', reject);
    run.closed.then(() => {
      watcher.close();
      reject(new Error(`Runner stopped before the held call: ${run.stderrText}`));
    });
    check();
  });
}

// SIGHUP reaches the whole group, as when a terminal closes. SIGTERM reaches
// the runner alone.
for (const [signalName, isForGroup] of [['SIGHUP', true], ['SIGTERM', false]]) {
  for (const heldCall of ['create', 'wait']) {
    test(`${signalName} during ${heldCall} closes the Orca terminal`, { skip, timeout: 60_000 }, async (context) => {
      const run = startHeldRun(context, heldCall);
      await waitForHeldCall(run, context);
      process.kill(isForGroup ? -run.child.pid : run.child.pid, signalName);
      await run.reported(new RegExp(`stopping on ${signalName}`));
      if (heldCall === 'create') run.release();
      assert.equal(await run.closed, 1, run.stderrText);
      assert.match(readFileSync(path.join(run.directory, 'calls'), 'utf8'),
        /^terminal close --terminal term_mock_123 --tab --json$/m, run.stderrText);
      assert.doesNotMatch(run.stderrText, /Completed/);
      assert.doesNotMatch(run.stderrText, /TypeError/);
    });
  }
}
