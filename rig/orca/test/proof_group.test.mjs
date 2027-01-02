import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { collectEvidence } from '../labs/support/proof_lane.mjs';
import { runProofGroup, verifyGroup } from '../proof_group.mjs';

const REPORT_PATH = fileURLToPath(new URL('../../expected/orca-tmux.json', import.meta.url));

function createGroup() {
  return {
    id: 'one', release: 10n, allStarted: 12n, stillRunning: 13n,
    lanes: [0, 1, 2, 3].map((id) => ({
      group: 'one', id, handle: String(id), socket: `s${id}`, directory: `d${id}`, log: `l${id}`,
      ready: BigInt(id + 1), end: 20n, started: true, gated: true,
      liveAtRelease: true, sawSection: true, sawSummaryAtCheck: false,
      complete: true, status: '0\n', exited: true,
    })),
  };
}

test('the same four gated panes must work concurrently and finish', () => {
  assert.doesNotThrow(() => verifyGroup(createGroup()));
  for (const change of [
    { group: 'old' }, { id: 1 }, { ready: 11n }, { end: 10n },
    { liveAtRelease: false }, { gated: false }, { sawSection: false },
    { sawSummaryAtCheck: true }, { started: false }, { complete: false },
    { status: null }, { status: '0extra' }, { exited: false },
  ]) {
    const group = createGroup();
    Object.assign(group.lanes[0], change);
    assert.throws(() => verifyGroup(group), JSON.stringify(Object.keys(change)));
  }
});

test('a group rejects missing lanes, shared identities and intervals that only overlap in pairs', () => {
  const spoil = [
    (group) => group.lanes.pop(),
    (group) => { group.lanes[1].handle = '0'; },
    (group) => { group.lanes[1].socket = 's0'; },
    (group) => { group.lanes[1].directory = 'd0'; },
    (group) => { group.lanes[1].log = 'l0'; },
    // Each neighbor overlaps, but the first ends before the last is ready.
    (group) => group.lanes.forEach((lane, index) => {
      Object.assign(lane, { ready: BigInt(index * 2), end: BigInt(index * 2 + 3) });
    }),
    (group) => { group.lanes[2].end = 13n; },
    (group) => { group.allStarted = 9n; },
    (group) => { group.stillRunning = 12n; },
    (group) => { group.release = null; },
  ];
  for (const change of spoil) {
    const group = createGroup();
    change(group);
    assert.throws(() => verifyGroup(group), String(change));
  }
});

/** Four lanes that share a clock, each with its own log, and a record of what was closed. */
function createFakeLanes(overrides = {}) {
  let time = 0n;
  const clock = () => { time += 1n; return time; };
  const closed = [];
  const lanes = [0, 1, 2, 3].map((id) => {
    let isReleased = false;
    let finish;
    const finished = new Promise((resolve) => { finish = resolve; });
    let reads = 0;
    const lane = {
      arrival: Promise.resolve({ group: 'one', id, ready: clock() }),
      finished,
      release: () => { isReleased = true; },
      readInfo: () => ({ handle: `h${id}`, socket: `s${id}`, directory: `d${id}` }),
      readLog: () => {
        reads += 1;
        const records = isReleased ? [{ kind: 'section' }] : [];
        // The run ends once the second sweep has read it.
        if (reads >= 2) {
          setImmediate(() => finish({
            end: clock(), started: true, gated: true, complete: true, status: '0\n', exited: true,
          }));
        }
        return { identity: `l${id}`, size: reads, records };
      },
      isRunning: () => true,
      stop: async () => { closed.push(id); },
    };
    return Object.assign(lane, overrides[id]?.(lane));
  });
  return { lanes, clock, closed };
}

const run = (fake, extra = {}) => runProofGroup(
  { groupId: 'one', timeoutMs: 200, ...fake, ...extra },
);

test('four live lanes are released together, witnessed, verified and closed', async () => {
  const fake = createFakeLanes();
  const group = await run(fake);
  assert.ok(group.release < group.allStarted && group.allStarted < group.stillRunning);
  assert.deepEqual(fake.closed.toSorted(), [0, 1, 2, 3]);
});

test('a lane that fails in any way closes every lane and fails the group', async () => {
  const never = new Promise(() => {});
  const failures = {
    'no arrival': () => ({ arrival: never }),
    'no terminal yet': () => ({ arrival: never, finished: never }),
    'failed gate': () => ({ arrival: Promise.reject(new Error('the gate failed')) }),
    'stale arrival': () => ({ arrival: Promise.resolve({ group: 'old', id: 2, ready: 1n }) }),
    'duplicate arrival': () => ({ arrival: Promise.resolve({ group: 'one', id: 0, ready: 1n }) }),
    'not live': () => ({ isRunning: () => false }),
    'no log after release': () => ({ readLog: () => ({ identity: 'l2', size: 0, records: [] }) }),
    'absent reply': () => ({ finished: never }),
  };
  for (const [name, change] of Object.entries(failures)) {
    const fake = createFakeLanes({ 2: change });
    await assert.rejects(run(fake), Error, name);
    assert.deepEqual(fake.closed.toSorted(), [0, 1, 2, 3], name);
  }
});

/** Evidence of a run that did all it should, for a lane that ends after the live check. */
const NORMAL_EVIDENCE = Object.freeze({
  end: 1000n, started: true, gated: true, complete: true, status: '0\n', exited: true,
});

/** Changes what each read of a fake lane's log returns; the lane still finishes normally. */
const spoilLog = (change) => (lane) => {
  const { readLog } = lane;
  let reads = 0;
  return { readLog: () => change(readLog(), reads += 1) };
};

test('each live check fails a group whose lanes otherwise finish normally', async () => {
  const cases = [
    ['summary at the second sweep', /lane 2 had finished at the live check/,
      spoilLog((log, read) => (read === 2 ? { ...log, records: [...log.records, { kind: 'summary' }] } : log))],
    // The witness waits for the section, so only the group's deadline ends it.
    ['no section', /the group did not finish within 200ms/, spoilLog((log) => ({ ...log, records: [] }))],
    ['truncated log', /a log was truncated/, spoilLog((log, read) => ({ ...log, size: 10 - read }))],
    ['replaced log', /a log was replaced/, spoilLog((log, read) => ({ ...log, identity: `l${read}` }))],
    // The arrival follows the exit, so the group would pass without the check.
    ['early exit', /lane 2 left before the release/, (lane) => ({
      arrival: new Promise((resolve) => { setImmediate(resolve, lane.arrival); }),
      finished: Promise.resolve(NORMAL_EVIDENCE),
    })],
  ];
  for (const [name, message, change] of cases) {
    const fake = createFakeLanes({ 2: change });
    await assert.rejects(run(fake), message, name);
    assert.deepEqual(fake.closed.toSorted(), [0, 1, 2, 3], name);
  }
});

/** What a good run leaves in its directory and record; a null file is left out. */
const GOOD_RUN = Object.freeze({
  'run/interval': 'ready 5\nend 20\n',
  'run/started': '123 456\n',
  'run/color_gate.log': '',
  'run/exit_code': '0\n',
  'run/probe.jsonl': '{"kind":"summary"}\n',
  'run/probe.jsonl.ready': '',
  'record/finished.json': '{"exited":true}',
});

function collectFixture(context, changes) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'tkp-evidence-'));
  context.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.mkdirSync(path.join(root, 'run'));
  fs.mkdirSync(path.join(root, 'record'));
  for (const [name, text] of Object.entries({ ...GOOD_RUN, ...changes })) {
    if (text !== null) fs.writeFileSync(path.join(root, name), text);
  }
  return collectEvidence(path.join(root, 'run'), path.join(root, 'record'), REPORT_PATH);
}

test('the evidence of a run directory decides the verdict on its lane', (context) => {
  const verify = (changes) => {
    const group = createGroup();
    Object.assign(group.lanes[0], collectFixture(context, changes));
    verifyGroup(group);
  };
  assert.doesNotThrow(() => verify({}));
  const cases = [
    [{ 'run/color_gate.log': 'no answer\n' }, /lane 0: gated/],
    [{ 'run/color_gate.log': null }, /lane 0: gated/],
    [{ 'run/interval': 'end 20\n' }, /lane 0: gated/],
    [{ 'run/started': null }, /lane 0: started/],
    [{ 'run/started': '123\n' }, /lane 0: started/],
    [{ 'run/exit_code': '1\n' }, /lane 0 left the status "1\\n"/],
    [{ 'run/exit_code': null }, /lane 0 left the status null/],
    [{ 'run/probe.jsonl': '' }, /lane 0: complete/],
    [{ 'run/probe.jsonl.ready': null }, /lane 0: complete/],
    [{ 'record/finished.json': '{"exited":false}' }, /lane 0: exited/],
    [{ 'record/finished.json': null }, /lane 0: exited/],
    [{ 'run/interval': 'ready 5\n' }, /the run has no end mark/],
  ];
  for (const [changes, message] of cases) {
    assert.throws(() => verify(changes), message, JSON.stringify(changes));
  }
});

test('a stop signal during the rendezvous or after release closes every lane', async () => {
  for (const change of [() => ({ arrival: new Promise(() => {}) }), () => ({ finished: new Promise(() => {}) })]) {
    const fake = createFakeLanes({ 3: change });
    const controller = new AbortController();
    const running = run(fake, { abortSignal: controller.signal, timeoutMs: 60_000 });
    setImmediate(() => controller.abort(new Error('stopped')));
    await assert.rejects(running, /stopped/);
    assert.deepEqual(fake.closed.toSorted(), [0, 1, 2, 3]);
  }
});
