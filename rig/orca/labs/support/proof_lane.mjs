/**
 * The real lanes of a proof group: the local endpoint their gates report to,
 * and one `rig/orca/run.sh` for each.
 */

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

import { buildReadySentinelPath, readCompleteJsonLines } from '../../../xterm/src/ready_waiter.mjs';
import { createProbeHold } from './probe_hold.mjs';
import { PROOF_ENVIRONMENT } from './run_record.mjs';

const REPOSITORY_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..');
const RUNNER_PATH = path.join(REPOSITORY_ROOT, 'rig', 'orca', 'run.sh');
const LANE_COUNT = 4;

function createLaneSlot() {
  const slot = { socket: null, isArrived: false };
  slot.arrival = new Promise((resolve, reject) => Object.assign(slot, { resolve, reject }));
  slot.arrival.catch(() => {});
  slot.release = () => slot.socket.write('release\n');
  return slot;
}

/** Takes one gate's line, `{"group","id","ready"}`. */
function admit(socket, line, { groupId, lanes, fail }) {
  const { group, id, ready } = JSON.parse(line);
  const slot = lanes[id];
  if (slot === undefined) return fail(new Error(`no lane ${id}`), socket);
  if (slot.isArrived) return fail(new Error(`duplicate arrival of lane ${id}`), socket);
  slot.isArrived = true;
  slot.socket = socket;
  if (group !== groupId) {
    slot.reject(new Error(`stale group from lane ${id}`));
    return socket.destroy();
  }
  return slot.resolve({ group, id, ready: BigInt(ready) });
}

/**
 * Listens on a socket of a new short directory. `lanes[id].arrival` settles when
 * that lane's gate reports, `release` lets it go, and `failure` rejects on an
 * arrival that belongs to no free lane.
 */
export async function createRendezvous(groupId) {
  // A socket's path must stay short, so not below the group directory.
  const directory = fs.mkdtempSync('/tmp/tkp-');
  const endpoint = path.join(directory, 's');
  const lanes = Array.from({ length: LANE_COUNT }, createLaneSlot);
  const sockets = new Set();
  let rejectFailure;
  const failure = new Promise((_, reject) => { rejectFailure = reject; });
  failure.catch(() => {});
  const fail = (error, socket) => { socket.destroy(); rejectFailure(error); };
  const server = net.createServer((socket) => {
    sockets.add(socket);
    let received = '';
    socket.setEncoding('utf8').on('error', () => {});
    socket.on('data', (text) => {
      received += text;
      if (!received.includes('\n')) return;
      admit(socket, received.slice(0, received.indexOf('\n')), { groupId, lanes, fail });
      received = '';
    });
  });
  await new Promise((resolve, reject) => server.once('error', reject).listen(endpoint, resolve));
  const close = () => {
    sockets.forEach((socket) => socket.destroy());
    server.close();
    fs.rmSync(directory, { recursive: true, force: true });
  };
  return { directory, endpoint, lanes, failure, close };
}

const readJson = (filePath) => (fs.existsSync(filePath) ? JSON.parse(fs.readFileSync(filePath, 'utf8')) : null);
const readText = (filePath) => (fs.existsSync(filePath) ? fs.readFileSync(filePath, 'utf8') : null);

/** The whole lines of a live log, with what shows it is still the same file. */
function readLiveLog(directory) {
  const logPath = directory === null ? null : path.join(directory, 'probe.jsonl');
  if (logPath === null || !fs.existsSync(logPath)) return { identity: null, size: 0, records: [] };
  const { dev, ino, size } = fs.statSync(logPath);
  return { identity: `${dev}:${ino}`, size, records: readCompleteJsonLines(logPath) };
}

/** What a run left behind, read from its own directory. Keeps a copy of it. */
export function collectEvidence(directory, record, reportPath) {
  fs.cpSync(directory, path.join(record, 'run'), { recursive: true });
  const marks = readText(path.join(directory, 'interval')) ?? '';
  const [, end] = marks.match(/^end ([0-9]+)$/m) ?? [];
  assert.ok(end !== undefined, 'the run has no end mark');
  const logPath = path.join(directory, 'probe.jsonl');
  const compare = path.join(REPOSITORY_ROOT, 'rig', 'xterm', 'src', 'expected_compare.mjs');
  execFileSync(process.execPath, [compare, reportPath, path.join(REPOSITORY_ROOT, 'rig', 'expected', 'orca-tmux.json')],
    { stdio: ['ignore', 'pipe', 'pipe'] });
  return {
    end: BigInt(end),
    started: /^[0-9]+ [0-9]+\n$/.test(readText(path.join(directory, 'started')) ?? ''),
    gated: readText(path.join(directory, 'color_gate.log')) === '' && /^ready [0-9]+$/m.test(marks),
    complete: fs.existsSync(buildReadySentinelPath(logPath))
      && readCompleteJsonLines(logPath).some((entry) => entry.kind === 'summary'),
    status: readText(path.join(directory, 'exit_code')),
    exited: readJson(path.join(record, 'finished.json'))?.exited === true,
  };
}

/** Starts the runner with its output in the group directory. */
function startRunner({ id, directory, target }, environment) {
  const output = fs.openSync(path.join(directory, `${id}.jsonl`), 'wx');
  const errors = fs.openSync(path.join(directory, `${id}.stderr`), 'wx');
  const child = spawn(RUNNER_PATH, ['--tmux', 'full', 'capability_probe'], {
    detached: true,
    stdio: ['ignore', output, errors],
    env: { ...process.env, CARGO_TARGET_DIR: target, ...environment },
  });
  fs.closeSync(output);
  fs.closeSync(errors);
  const closed = new Promise((resolve, reject) => {
    child.on('error', reject);
    child.on('close', resolve);
  });
  return { child, closed };
}

/** Ends a lane's hold and then its runner, even when the hold fails to end. */
export async function stopRunner(probeHold, { child, closed }) {
  try {
    await probeHold.stop();
  } finally {
    if (child.exitCode === null && child.signalCode === null) process.kill(-child.pid, 'SIGTERM');
    await closed;
  }
}

/** One runner as `runProofGroup` sees a lane. */
export function createRunnerLane({ id, groupId, rendezvous, directory, target, launcher }) {
  const record = path.join(directory, `lane-${id}`);
  fs.mkdirSync(record);
  const { child, closed } = startRunner({ id, directory, target }, {
    [PROOF_ENVIRONMENT]: JSON.stringify({ group: groupId, id, endpoint: rendezvous.endpoint, record, launcher }),
  });
  const readRun = () => readJson(path.join(record, 'run.json'));
  const finished = closed.then((status) => {
    assert.equal(status, 0, `lane ${id} failed: see ${id}.stderr`);
    return collectEvidence(readRun().directory, record, path.join(directory, `${id}.jsonl`));
  });
  finished.catch(() => {});
  const slot = rendezvous.lanes[id];
  // The gate can report before the runner has its terminal's handle.
  const arrival = slot.arrival.then(async (arrived) => {
    while (readRun() === null && child.exitCode === null) await pause(10);
    return arrived;
  });
  arrival.catch(() => {});
  const probeHold = createProbeHold();
  return {
    release: slot.release,
    hold: () => probeHold.hold(() => readRun()?.directory ?? null),
    resume: probeHold.resume,
    arrival,
    finished,
    readInfo: readRun,
    readLog: () => readLiveLog(readRun()?.directory ?? null),
    isRunning() {
      const run = readRun();
      return run !== null && child.exitCode === null && !fs.existsSync(path.join(run.directory, 'exit_code'));
    },
    // The runner closes its terminal and tmux server when it is told to stop.
    stop: () => stopRunner(probeHold, { child, closed }),
  };
}
