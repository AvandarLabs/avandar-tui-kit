import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { cleanupManagedSession, mergeProbeArgs } from '../../src/labs/support/managed_session.mjs';

test('mergeProbeArgs deduplicates managed capability_probe flags while preserving custom flags', () => {
  assert.deepEqual(mergeProbeArgs(['--push-kitty'], ['--push-kitty']), ['--push-kitty']);
  const managedOsc52 = ['--batch', '--osc52', 'managed-token', '--osc52-form', 'plain'];
  const extraOsc52 = ['--batch', '--osc52', 'extra-token', '--osc52-form', 'tmux', '--push-kitty'];
  assert.deepEqual(mergeProbeArgs(managedOsc52, extraOsc52), [...managedOsc52, '--push-kitty']);
  const customFlags = ['--custom', 'one', '--custom', 'two'];
  assert.deepEqual(mergeProbeArgs([], customFlags), customFlags);
});

test('cleanupManagedSession closes bridge and deletes scratchDir when dispose throws', async () => {
  const scratchDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tuikit-cleanup-'));
  let hasClosedBridge = false;
  const failingSession = { async dispose() { throw new Error('simulated dispose failure'); } };
  const stubBridge = { async close() { hasClosedBridge = true; } };
  await assert.rejects(
    () => cleanupManagedSession(failingSession, stubBridge, scratchDir),
    /simulated dispose failure/,
  );
  assert.equal(hasClosedBridge, true);
  assert.equal(fs.existsSync(scratchDir), false);
});
