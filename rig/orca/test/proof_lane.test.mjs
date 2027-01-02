import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { joinRendezvous } from '../labs/support/color_gate.mjs';
import { createRendezvous, stopRunner } from '../labs/support/proof_lane.mjs';
import { withOrcaSession } from '../labs/support/terminal_session.mjs';

const GATE_PATH = fileURLToPath(new URL('../labs/support/color_gate.mjs', import.meta.url));

function createDirectory(context) {
  const directory = mkdtempSync(path.join(tmpdir(), 'tkp-test-'));
  context.after(() => rmSync(directory, { recursive: true, force: true }));
  return directory;
}

test('gates arrive over the local endpoint and are released together', async (context) => {
  const rendezvous = await createRendezvous('one');
  context.after(() => rendezvous.close());
  const passed = [0, 1].map((id) => joinRendezvous(
    { group: 'one', id, endpoint: rendezvous.endpoint }, { ready: BigInt(id + 5), timeoutMs: 5000 },
  ));
  assert.deepEqual(await rendezvous.lanes[1].arrival, { group: 'one', id: 1, ready: 6n });
  assert.equal((await rendezvous.lanes[0].arrival).ready, 5n);
  rendezvous.lanes[0].release();
  rendezvous.lanes[1].release();
  await Promise.all(passed);
});

test('a stale, duplicate or unreleased participant fails', async (context) => {
  const rendezvous = await createRendezvous('one');
  context.after(() => rendezvous.close());
  const join = (group, id, timeoutMs = 5000) => joinRendezvous(
    { group, id, endpoint: rendezvous.endpoint }, { ready: 1n, timeoutMs },
  );
  const stale = assert.rejects(join('old', 0));
  await assert.rejects(rendezvous.lanes[0].arrival, /stale/);
  await stale;
  await assert.rejects(join('one', 2, 100), /release/);
  const duplicate = assert.rejects(join('one', 2));
  await assert.rejects(rendezvous.failure, /duplicate/);
  await duplicate;
});

test('a hold that fails to stop still ends the runner', async (context) => {
  const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { detached: true, stdio: 'ignore' });
  context.after(() => child.kill('SIGKILL'));
  let signal = null;
  const closed = new Promise((resolve) => { child.on('close', (_code, closedBy) => { signal = closedBy; resolve(); }); });
  const probeHold = { stop: async () => { throw new Error('no such hold'); } };
  await assert.rejects(stopRunner(probeHold, { child, closed }), /no such hold/);
  assert.equal(signal, 'SIGTERM');
});

test('a gate that waited for no color answer cannot join a group', async (context) => {
  const directory = createDirectory(context);
  writeFileSync(path.join(directory, 'proof.json'), JSON.stringify({ group: 'one', id: 0, endpoint: '/nowhere' }));
  const interval = path.join(directory, 'interval');
  const stderr = await new Promise((resolve) => {
    execFile(process.execPath, [GATE_PATH, '1000', interval], (error, _stdout, errorText) => {
      assert.equal(error?.code, 1);
      resolve(errorText);
    });
  });
  assert.match(stderr, /proof group/);
});

test('only a proof run writes the rendezvous details and keeps its directory', async (context) => {
  for (const isProof of [false, true]) {
    const record = createDirectory(context);
    let directory = null;
    const runtime = {
      program: 'custom_example', binaryPath: '/bin/custom_example', tmuxMode: null, timeoutMs: 1000,
      driver: { create: async () => 'term_test', close: async () => {} },
      proof: isProof ? { group: 'one', id: 3, endpoint: '/tmp/sock', record } : null,
    };
    await withOrcaSession(runtime, [], async (session) => { directory = path.dirname(session.logPath); });
    context.after(() => rmSync(directory, { recursive: true, force: true }));
    assert.equal(existsSync(path.join(directory, 'proof.json')), isProof);
    assert.equal(existsSync(path.join(record, 'finished.json')), isProof);
    if (!isProof) continue;
    const info = JSON.parse(readFileSync(path.join(record, 'run.json'), 'utf8'));
    assert.deepEqual(info, { directory, socket: null, handle: 'term_test' });
    assert.equal(JSON.parse(readFileSync(path.join(directory, 'proof.json'), 'utf8')).id, 3);
  }
});
