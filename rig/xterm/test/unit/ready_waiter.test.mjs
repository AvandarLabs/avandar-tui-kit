import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';

import {
  buildReadySentinelPath,
  readJsonLines,
  waitForLogRecords,
  waitForProbeReady,
} from '../../src/ready_waiter.mjs';
import { withTempDirectory } from '../fixtures/temp_directory.mjs';

test('waitForProbeReady resolves immediately when sentinel and ready record already exist', async () => {
  await withTempDirectory('rig-xterm-ready-immediate-', async (tempDir) => {
    const logPath = path.join(tempDir, 'probe.jsonl');
    fs.writeFileSync(logPath, '{"kind":"section","section":"identity"}\n{"kind":"ready"}\n', 'utf8');
    fs.writeFileSync(buildReadySentinelPath(logPath), 'ready\n', 'utf8');

    const records = await waitForProbeReady(logPath, 2000);
    assert.equal(records.length, 2);
    assert.equal(records[0].section, 'identity');
    assert.equal(records[1].kind, 'ready');
    assert.deepEqual(readJsonLines(logPath), records);
  });
});

test('waitForProbeReady wakes via fs.watch when ready sentinel arrives asynchronously', async () => {
  await withTempDirectory('rig-xterm-ready-async-', async (tempDir) => {
    const logPath = path.join(tempDir, 'probe.jsonl');
    const readyPromise = waitForProbeReady(logPath, 3000);
    setImmediate(() => {
      fs.writeFileSync(logPath, '{"kind":"summary","mode":"batch"}\n{"kind":"ready"}\n', 'utf8');
      fs.writeFileSync(buildReadySentinelPath(logPath), 'ready\n', 'utf8');
    });
    const records = await readyPromise;
    assert.equal(records.length, 2);
    assert.equal(records[1].kind, 'ready');
  });
});

test('waitForProbeReady rejects immediately when child exits before writing ready sentinel', async () => {
  await withTempDirectory('rig-xterm-ready-crash-', async (tempDir) => {
    const crashLogPath = path.join(tempDir, 'crashed.jsonl');
    await assert.rejects(
      () => waitForProbeReady(crashLogPath, 5000, Promise.resolve({ exitCode: 101, signal: 0 })),
      /exited before writing ready sentinel/i,
    );
  });
});

test('waitForProbeReady rejects after timeoutMs when sentinel never arrives', async () => {
  await withTempDirectory('rig-xterm-ready-timeout-', async (tempDir) => {
    await assert.rejects(
      () => waitForProbeReady(path.join(tempDir, 'missing.jsonl'), 80),
      /timed out/i,
    );
  });
});

test('waitForLogRecords ignores incomplete trailing lines and resolves on complete match', async () => {
  await withTempDirectory('rig-xterm-log-wait-', async (tempDirectory) => {
    const logPath = path.join(tempDirectory, 'events.jsonl');
    fs.writeFileSync(logPath, '{"kind":"event","code":"up"}\n{"kind":"event","code":"f2"', 'utf8');
    const waitPromise = waitForLogRecords(
      logPath,
      (records) => records.find((record) => record.code === 'f2') ?? null,
      { timeoutMs: 3000 },
    );
    setImmediate(() => {
      fs.appendFileSync(logPath, ',"key_kind":"press"}\n', 'utf8');
    });
    const matchedRecord = await waitPromise;
    assert.equal(matchedRecord.code, 'f2');
    assert.equal(matchedRecord.key_kind, 'press');
  });
});
