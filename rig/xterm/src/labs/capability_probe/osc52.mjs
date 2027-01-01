/** Sends clipboard text in each OSC 52 form and records who received it. */

import assert from 'node:assert/strict';

import { waitForProbeReady } from '../../ready_waiter.mjs';
import { withManagedSession } from '../support/managed_session.mjs';

async function readActiveTmuxBuffer(runtime, session) {
  if (runtime.tmuxMode === null) {
    return null;
  }
  if (typeof session.readTmuxBuffer === 'function') {
    return session.readTmuxBuffer();
  }
  return typeof runtime.readTmuxBuffer === 'function' ? runtime.readTmuxBuffer(session) : null;
}

async function runSingleOsc52Probe(runtime, form, token) {
  const managedOsc52Args = ['--batch', '--osc52', token, '--osc52-form', form];
  return withManagedSession(
    runtime,
    managedOsc52Args,
    async (sessionContext) => {
      await waitForProbeReady(
        sessionContext.logPath,
        sessionContext.timeoutMs,
        sessionContext.session.exitPromise,
      );
      const exitOutcome = await sessionContext.session.waitForExit(sessionContext.timeoutMs);
      assert.equal(exitOutcome.exitCode, 0, `osc52 (${form}) exited with ${exitOutcome.exitCode}`);

      const terminalState = await sessionContext.bridge.getTerminalState(sessionContext.timeoutMs);
      const tmuxBuffer = await readActiveTmuxBuffer(runtime, sessionContext.session);
      if (runtime.tmuxMode === null) {
        assert.ok(
          terminalState.osc52Payloads.some((payload) => payload.decodedText === token),
          `expected xterm.js OSC 52 payload '${token}' in direct xterm.js run`,
        );
      }
      return { form, token, osc52Payloads: terminalState.osc52Payloads, tmuxBuffer };
    },
    `osc52-${form}`,
  );
}

/** Runs one session per OSC 52 form the configuration can tell apart. */
export async function executeOsc52Scenario(runtime) {
  const probeConfigs =
    runtime.tmuxMode === null
      ? [{ form: 'plain', token: 'tuikit-xterm-osc52-plain' }]
      : [
          { form: 'plain', token: 'tuikit-tmux-osc52-plain' },
          { form: 'tmux', token: 'tuikit-tmux-osc52-wrapped' },
          { form: 'both', token: 'tuikit-tmux-osc52-both' },
        ];
  const probes = [];
  for (const probeConfig of probeConfigs) {
    probes.push(await runSingleOsc52Probe(runtime, probeConfig.form, probeConfig.token));
  }
  return { scenario: 'osc52', probes };
}
