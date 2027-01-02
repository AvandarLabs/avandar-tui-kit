#!/usr/bin/env node
/**
 * Runs four full tmux capability probes that are all live at one time: each is
 * held before its background color query until all four are
 * (docs/tmux-color-answers.md).
 *
 * `node rig/orca/proof_group.mjs <new-group-directory> <targets-root>`, where
 * the root holds the warmed Cargo targets `0` through `3`. The group directory
 * gets `0.jsonl` through `3.jsonl`, each lane's evidence and `group.json`.
 */

import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

import { buildLauncher } from './labs/support/probe_hold.mjs';
import { createRendezvous, createRunnerLane } from './labs/support/proof_lane.mjs';

const LANE_IDS = [0, 1, 2, 3];
// Each lane's own deadlines are shorter; this only ends a group that hangs.
const GROUP_TIMEOUT_MS = 120_000;
const UNIQUE_FIELDS = ['id', 'handle', 'socket', 'directory', 'log'];
const REQUIRED_FLAGS = [
  'started', 'gated', 'liveAtRelease', 'sawSection', 'progressed', 'complete', 'exited',
];

function verifyLane(group, lane) {
  const name = `lane ${lane.id}`;
  assert.equal(lane.group, group.id, `${name} belongs to another group`);
  assert.ok(LANE_IDS.includes(lane.id), `${name} is no lane of a group`);
  for (const flag of REQUIRED_FLAGS) assert.equal(lane[flag], true, `${name}: ${flag}`);
  assert.equal(lane.sawSummaryAtCheck, false, `${name} had finished at the live check`);
  assert.equal(lane.sawBackgroundAtCheck, false, `${name} had its background query behind it`);
  assert.equal(lane.status, '0\n', `${name} left the status ${JSON.stringify(lane.status)}`);
  assert.ok(lane.ready <= group.release, `${name} was ready after the release`);
  assert.ok(group.resume < lane.end, `${name} ended before the hold did`);
}

/**
 * Throws unless `group` shows four lanes with their own identities that were
 * released once, were all held at one time with work ahead of them and each
 * then finished with its own evidence. Times are host monotonic nanoseconds.
 */
export function verifyGroup(group) {
  assert.equal(group.lanes.length, LANE_IDS.length, 'a group has four lanes');
  for (const field of UNIQUE_FIELDS) {
    const values = group.lanes.map((lane) => lane[field]);
    assert.ok(values.every((value) => value !== undefined && value !== null), `a lane has no ${field}`);
    assert.equal(new Set(values).size, LANE_IDS.length, `two lanes share one ${field}`);
  }
  for (const time of [group.release, group.held, group.allStarted, group.stillRunning, group.resume]) {
    assert.equal(typeof time, 'bigint', 'the group has no release, hold or live check time');
  }
  assert.ok(group.release < group.held, 'the probes were held before the release');
  assert.ok(group.held <= group.allStarted, 'the live check began before every probe was held');
  assert.ok(group.allStarted < group.stillRunning, 'the second sweep did not follow the first');
  assert.ok(group.stillRunning < group.resume, 'a probe was let go during the live check');
  group.lanes.forEach((lane) => verifyLane(group, lane));
}

/** Rejects when the group runs out of time or is told to stop. */
function watchGroup(timeoutMs, abortSignal) {
  const controller = new AbortController();
  let timer;
  const failed = new Promise((_, reject) => {
    const fail = (error) => { controller.abort(); reject(error); };
    timer = setTimeout(() => fail(new Error(`the group did not finish within ${timeoutMs}ms`)), timeoutMs);
    abortSignal?.addEventListener('abort', () => fail(abortSignal.reason), { once: true });
  });
  failed.catch(() => {});
  return { failed, signal: controller.signal, end: () => { clearTimeout(timer); controller.abort(); } };
}

async function awaitArrival(groupId, lane, id) {
  const early = lane.finished.then(() => { throw new Error(`lane ${id} left before the release`); });
  const arrival = await Promise.race([lane.arrival, early]);
  assert.equal(arrival.group, groupId, `lane ${id} arrived for another group`);
  assert.equal(arrival.id, id, `lane ${id} arrived as lane ${arrival.id}`);
  return arrival;
}

/** Reads a lane's log, and throws when it is not the log seen before, only longer. */
function readSameLog(lane, seen) {
  const log = lane.readLog();
  if (seen.identity !== undefined) {
    assert.equal(log.identity, seen.identity, 'a log was replaced');
    assert.ok(log.size >= seen.size, 'a log was truncated');
  }
  if (log.identity !== null) Object.assign(seen, { identity: log.identity, size: log.size });
  return log;
}

const hasKind = (log, kind) => log.records.some((record) => record.kind === kind);

/** Whether the last section, with the probe's background query, has begun. */
const hasBackground = (log) => log.records.some((record) => JSON.stringify(record).includes('background_color'));

/** Sees a section in all four logs, then no summary or background query in any of them. */
async function witnessLive(lanes, clock, signal) {
  const logs = lanes.map(() => ({}));
  const waiting = new Set(LANE_IDS);
  while (waiting.size > 0) {
    for (const id of waiting) {
      if (hasKind(readSameLog(lanes[id], logs[id]), 'section')) waiting.delete(id);
    }
    if (waiting.size > 0) await pause(1, undefined, { signal });
  }
  const allStarted = clock();
  const stillRunning = clock();
  const sweep = lanes.map((lane, id) => readSameLog(lane, logs[id]));
  return {
    allStarted, stillRunning, logs,
    sawSummary: sweep.map((log) => hasKind(log, 'summary')),
    sawBackground: sweep.map(hasBackground),
    heldCounts: sweep.map((log) => log.records.length),
  };
}

async function awaitHold(lane, id) {
  const early = lane.finished.then(() => { throw new Error(`lane ${id} left before it was held`); });
  await Promise.race([lane.hold(), early]);
}

/** Holds all four probes, looks at them while nothing moves and lets them go. */
async function witnessHeld({ lanes, clock }, watch) {
  const within = (promise) => Promise.race([promise, watch.failed]);
  await within(Promise.all(lanes.map(awaitHold)));
  const held = clock();
  const witness = await within(witnessLive(lanes, clock, watch.signal));
  const resume = clock();
  await within(Promise.all(lanes.map((lane) => lane.resume())));
  return { ...witness, held, resume };
}

async function observeGroup({ groupId, lanes, clock }, watch) {
  const within = (promise) => Promise.race([promise, watch.failed]);
  const arrivals = await within(Promise.all(lanes.map((lane, id) => awaitArrival(groupId, lane, id))));
  const live = lanes.map((lane) => lane.isRunning());
  assert.ok(live.every(Boolean), 'a lane was not live at the release');
  const release = clock();
  lanes.forEach((lane) => lane.release());
  const witness = await witnessHeld({ lanes, clock }, watch);
  const evidence = await within(Promise.all(lanes.map((lane) => lane.finished)));
  return {
    id: groupId,
    release,
    held: witness.held,
    allStarted: witness.allStarted,
    stillRunning: witness.stillRunning,
    resume: witness.resume,
    lanes: lanes.map((lane, id) => ({
      ...evidence[id],
      ...lane.readInfo(),
      group: arrivals[id].group,
      id: arrivals[id].id,
      ready: arrivals[id].ready,
      log: readSameLog(lane, witness.logs[id]).identity,
      liveAtRelease: live[id],
      sawSection: true,
      sawSummaryAtCheck: witness.sawSummary[id],
      sawBackgroundAtCheck: witness.sawBackground[id],
      progressed: readSameLog(lane, witness.logs[id]).records.length > witness.heldCounts[id],
    })),
  };
}

/**
 * Holds four lanes until all have passed their gate and releases them, holds
 * their probes until all four are, sees them all unfinished, lets them go and
 * returns the verified group. Every lane is stopped, whatever
 * happens.
 */
export async function runProofGroup(options) {
  const watch = watchGroup(options.timeoutMs, options.abortSignal);
  try {
    const group = await observeGroup(options, watch);
    verifyGroup(group);
    return group;
  } finally {
    watch.end();
    const stops = await Promise.allSettled(options.lanes.map((lane) => lane.stop()));
    stops.filter(({ status }) => status === 'rejected').forEach(({ reason }) => {
      process.stderr.write(`\u26a0\ufe0f Could not stop a lane: ${reason.message}\n`);
    });
  }
}

const toJson = (value) => JSON.stringify(
  value, (_key, field) => (typeof field === 'bigint' ? field.toString() : field), 2,
);

async function main([groupText, targetsText]) {
  assert.ok(groupText && targetsText, 'usage: proof_group.mjs <new-group-directory> <targets-root>');
  const directory = path.resolve(groupText);
  const targets = path.resolve(targetsText);
  fs.mkdirSync(directory);
  const groupId = crypto.randomUUID();
  const rendezvous = await createRendezvous(groupId);
  const controller = new AbortController();
  const stop = (signalName) => controller.abort(new Error(`stopped by ${signalName}`));
  ['SIGHUP', 'SIGINT', 'SIGTERM'].forEach((signalName) => process.on(signalName, stop));
  rendezvous.failure.catch((error) => controller.abort(error));
  try {
    const launcher = buildLauncher(rendezvous.directory);
    const lanes = LANE_IDS.map((id) => createRunnerLane(
      { id, groupId, rendezvous, directory, launcher, target: path.join(targets, `${id}`) }));
    const group = await runProofGroup({
      groupId, lanes, clock: process.hrtime.bigint, timeoutMs: GROUP_TIMEOUT_MS, abortSignal: controller.signal,
    });
    fs.writeFileSync(path.join(directory, 'group.json'), `${toJson(group)}\n`);
    group.lanes.forEach((lane) => fs.rmSync(lane.directory, { recursive: true, force: true }));
    const intervals = group.lanes.map((lane) => `ATK30_INTERVAL ${lane.ready} ${lane.end}`);
    process.stderr.write(`${intervals.join('\n')}\nATK30_HOLD ${group.held} ${group.resume}\n`);
  } finally {
    rendezvous.close();
  }
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main(process.argv.slice(2)).catch((error) => {
    process.stderr.write(`\u274c proof_group.mjs: ${error.message}\n`);
    process.exitCode = 1;
  });
}
