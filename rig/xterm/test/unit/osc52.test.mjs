import assert from 'node:assert/strict';
import test from 'node:test';

import { decodeOsc52Payload } from '../../src/osc52.mjs';

test('decodeOsc52Payload decodes ASCII, UTF-8 CJK/emoji, empty clear, and query payloads', () => {
  const asciiDecoded = decodeOsc52Payload('c;cHJvYmUtMQ==');
  assert.equal(asciiDecoded.raw, 'c;cHJvYmUtMQ==');
  assert.equal(asciiDecoded.selection, 'c');
  assert.equal(asciiDecoded.decodedText, 'probe-1');
  assert.equal(asciiDecoded.isQuery, false);
  assert.equal(asciiDecoded.isValid, true);

  const utf8Sample = '\u4f60\u597d\ud83e\udd80';
  const utf8Decoded = decodeOsc52Payload(`pc;${Buffer.from(utf8Sample, 'utf8').toString('base64')}`);
  assert.equal(utf8Decoded.selection, 'pc');
  assert.equal(utf8Decoded.decodedText, utf8Sample);

  const clearDecoded = decodeOsc52Payload('c;');
  assert.equal(clearDecoded.decodedText, '');
  assert.equal(clearDecoded.isValid, true);

  const queryDecoded = decodeOsc52Payload('s0;?');
  assert.equal(queryDecoded.decodedText, null);
  assert.equal(queryDecoded.isQuery, true);
  assert.equal(queryDecoded.isValid, true);
});

test('decodeOsc52Payload marks malformed OSC 52 payloads invalid without throwing', () => {
  for (const malformedInput of ['cHJvYmUtMQ==', 'c;not-valid-base64!!!', 'c;abc', 'c;//8=']) {
    const decoded = decodeOsc52Payload(malformedInput);
    assert.equal(decoded.decodedText, null);
    assert.equal(decoded.isValid, false);
  }
});
