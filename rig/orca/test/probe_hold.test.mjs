import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { buildLauncher, createProbeHold } from '../labs/support/probe_hold.mjs';
import { withOrcaSession } from '../labs/support/terminal_session.mjs';

function createDirectory(context) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'tkp-hold-'));
  context.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  return directory;
}

/** The command a session types into its terminal. */
async function readTypedCommand(context, proof) {
  let typed;
  const runtime = {
    program: 'custom_example', binaryPath: '/bin/custom_example', tmuxMode: null, timeoutMs: 1000, proof,
    driver: { create: async (command) => { typed = command; return 'term_test'; }, close: async () => {} },
  };
  const directory = createDirectory(context);
  const outerRoot = process.env.TMPDIR;
  process.env.TMPDIR = directory;
  try {
    await withOrcaSession(runtime, [], async () => {});
  } finally {
    if (outerRoot === undefined) delete process.env.TMPDIR; else process.env.TMPDIR = outerRoot;
  }
  return typed;
}

test('only a run of a proof group starts its program through the launcher', async (context) => {
  const ordinary = await readTypedCommand(context, null);
  assert.match(ordinary, /; '\/bin\/custom_example' '--log' "\$d\/probe.jsonl"; /);
  assert.doesNotMatch(ordinary, /held/);
  const record = createDirectory(context);
  const held = await readTypedCommand(context, { group: 'one', id: 0, endpoint: '/e', record, launcher: '/tmp/x' });
  assert.match(held, /; '\/tmp\/x' "\$d\/held" '\/bin\/custom_example' '--log' /);
});

test('the launcher starts its program stopped, under the same process ID', {
  skip: process.platform !== 'darwin' && 'the hold is for macOS',
}, async (context) => {
  const directory = createDirectory(context);
  const launcher = buildLauncher(directory);
  const child = spawn(launcher, [path.join(directory, 'held'), '/bin/echo', 'ran'], { stdio: ['ignore', 'pipe', 'inherit'] });
  context.after(() => child.kill('SIGKILL'));
  let output = '';
  child.stdout.setEncoding('utf8').on('data', (text) => { output += text; });
  const closed = new Promise((resolve) => { child.on('close', resolve); });
  const state = () => execFileSync('ps', ['-o', 'stat=', '-p', `${child.pid}`], { encoding: 'utf8' });
  const readHeld = () => (fs.existsSync(path.join(directory, 'held'))
    ? fs.readFileSync(path.join(directory, 'held'), 'utf8') : '');
  while (readHeld() !== `${child.pid}\n` || !state().startsWith('T')) {
    assert.equal(child.exitCode, null, 'the program ran to its end');
  }
  assert.equal(output, '');
  child.kill('SIGCONT');
  assert.equal(await closed, 0);
  assert.equal(output, 'ran\n');
});

/** A debugger that follows the protocol of `hold_probe.py`, doing what `behavior` says. */
function fakeDebugger(behavior) {
  const script = `
    const behavior = ${JSON.stringify(behavior)};
    if (behavior === 'refuse') { console.log('NOHOLD no breakpoint'); process.exit(0); }
    if (behavior === 'silent') setInterval(() => {}, 1000);
    else console.log('HELD some_function');
    process.stdin.once('data', () => { console.log(behavior === 'stuck' ? 'NOHOLD not detached' : 'RELEASED'); process.exit(0); });
  `;
  return () => [process.execPath, '-e', script];
}

/** A run directory whose held process is a real one that only waits. */
function createHeldRun(context) {
  const directory = createDirectory(context);
  const probe = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
  const exited = new Promise((resolve) => { probe.on('exit', (_code, signal) => resolve(signal)); });
  context.after(() => probe.kill('SIGKILL'));
  fs.writeFileSync(path.join(directory, 'held'), `${probe.pid}\n`);
  return { directory, probe, exited };
}

test('a hold is reported, released, and refused when the debugger cannot hold', async (context) => {
  const { directory } = createHeldRun(context);
  const good = createProbeHold({ debuggerCommand: fakeDebugger('good') });
  await good.hold(() => directory);
  await good.resume();
  await assert.rejects(createProbeHold({ debuggerCommand: fakeDebugger('refuse') }).hold(() => directory),
    /no breakpoint/);
  const stuck = createProbeHold({ debuggerCommand: fakeDebugger('stuck') });
  await stuck.hold(() => directory);
  await assert.rejects(stuck.resume(), /not detached/);
});

test('stopping a hold kills the held program and the debugger', async (context) => {
  for (const behavior of ['good', 'silent']) {
    const { directory, exited } = createHeldRun(context);
    const hold = createProbeHold({ debuggerCommand: fakeDebugger(behavior) });
    const held = hold.hold(() => directory).catch((error) => error);
    if (behavior === 'good') await held;
    await hold.stop();
    assert.equal(await exited, 'SIGKILL', behavior);
    await held;
  }
});

test('a stop ends the debugger before it kills the held program', async (context) => {
  const { directory, probe, exited } = createHeldRun(context);
  let debuggerPid = null;
  const debuggerCommand = () => {
    const [program, flag, script] = fakeDebugger('good')();
    return [program, flag, `require('node:fs').writeFileSync(${JSON.stringify(path.join(directory, 'debugger'))}, String(process.pid));${script}`];
  };
  const hold = createProbeHold({ debuggerCommand });
  await hold.hold(() => directory);
  debuggerPid = Number(fs.readFileSync(path.join(directory, 'debugger'), 'utf8'));
  const kill = process.kill.bind(process);
  let wasDebuggerAlive = null;
  context.mock.method(process, 'kill', (pid, signal) => {
    if (pid === probe.pid) {
      try { kill(debuggerPid, 0); wasDebuggerAlive = true; } catch { wasDebuggerAlive = false; }
    }
    return kill(pid, signal);
  });
  await hold.stop();
  assert.equal(await exited, 'SIGKILL');
  assert.equal(wasDebuggerAlive, false);
});

test('stopping a hold that never found its program leaves nothing waiting', async () => {
  const hold = createProbeHold({ debuggerCommand: fakeDebugger('good') });
  const held = assert.rejects(hold.hold(() => null), /stopped before the program was held/);
  await hold.stop();
  await held;
});

test('a run that has its status is not killed by a stop', async (context) => {
  const { directory, probe } = createHeldRun(context);
  fs.writeFileSync(path.join(directory, 'exit_code'), '0\n');
  const hold = createProbeHold({ debuggerCommand: fakeDebugger('good') });
  await hold.hold(() => directory);
  await hold.stop();
  assert.equal(probe.exitCode, null);
  assert.equal(probe.signalCode, null);
});
