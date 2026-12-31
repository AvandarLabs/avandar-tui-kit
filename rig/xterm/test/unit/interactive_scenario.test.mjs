import assert from 'node:assert/strict';
import test from 'node:test';

import { hasDeliveredPastePayload } from '../../src/labs/capability_probe/interactive.mjs';

test('hasDeliveredPastePayload waits for full alpha+beta key burst when bracketed paste is off', () => {
  const pasteRecord = { kind: 'event', event_type: 'paste', text: 'alpha\rbeta' };
  assert.equal(hasDeliveredPastePayload([pasteRecord]), true);
  const keyPress = (code) => ({ kind: 'event', event_type: 'key', key_kind: 'press', code });
  const keyRelease = (code) => ({ kind: 'event', event_type: 'key', key_kind: 'release', code });
  const partialEvents = [
    keyPress('char:a'),
    keyRelease('char:a'),
    ...['l', 'p', 'h', 'a'].map((letter) => keyPress(`char:${letter}`)),
    keyPress('enter'),
    ...['b', 'e', 't'].map((letter) => keyPress(`char:${letter}`)),
  ];
  assert.equal(hasDeliveredPastePayload(partialEvents), false);
  assert.equal(hasDeliveredPastePayload([...partialEvents, keyPress('char:a')]), true);
});
