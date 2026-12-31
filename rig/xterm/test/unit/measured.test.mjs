import assert from 'node:assert/strict';
import test from 'node:test';

import { buildMeasuredPath, readMeasured } from '../../src/labs/support/measured.mjs';

test('buildMeasuredPath names the recording of each configuration, and null where there is none', () => {
  const cases = [
    [{ platform: 'macos', tmux: 'none' }, 'rig/expected/xterm-macos.json'],
    [{ platform: 'linux', tmux: 'stock' }, 'rig/expected/xterm-tmux-stock-linux.json'],
    [{ platform: 'windows', tmux: 'none' }, 'rig/expected/xterm-windows.json'],
    [{ platform: 'windows', tmux: 'full' }, null],
    [{ terminal: 'orca', platform: 'macos', tmux: 'none' }, 'rig/expected/orca.json'],
    [{ terminal: 'orca', platform: 'macos', tmux: 'full' }, 'rig/expected/orca-tmux.json'],
  ];
  for (const [configuration, expectedPath] of cases) {
    assert.equal(buildMeasuredPath(configuration), expectedPath, JSON.stringify(configuration));
  }
});

test('readMeasured returns the recorded answers and refuses a configuration never measured', () => {
  assert.equal(readMeasured({ platform: 'macos', tmux: 'none' }).background_color.is_dark, true);
  assert.equal(readMeasured({ platform: 'linux', tmux: 'full' }).background_color.answered, false);
  assert.throws(() => readMeasured({ platform: 'windows', tmux: 'full' }), /No answers were measured/);
});
