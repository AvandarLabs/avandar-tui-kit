import assert from 'node:assert/strict';
import test from 'node:test';

import {
  cellCenterToViewportPx,
  clickCell,
  dragAcrossCells,
  movePointerAcrossCells,
  wheelAtCell,
} from '../../src/cell_coords.mjs';
import { SAMPLE_TERMINAL_STATE } from '../fixtures/sample_terminal_state.mjs';

function createFakePlaywrightPage(recordedActions, options = {}) {
  return {
    keyboard: {
      async down(keyName) {
        recordedActions.push(`keyDown:${keyName}`);
      },
      async up(keyName) {
        recordedActions.push(`keyUp:${keyName}`);
      },
    },
    mouse: {
      async click(coordX, coordY, clickOptions) {
        recordedActions.push(`click:${coordX},${coordY}:${clickOptions.button}:${clickOptions.clickCount}`);
        if (options.shouldFailClick) {
          throw new Error('synthetic click failure');
        }
      },
      async move(coordX, coordY, moveOptions) {
        recordedActions.push(`move:${coordX},${coordY}:${moveOptions?.steps ?? 1}`);
      },
      async down(downOptions) {
        recordedActions.push(`down:${downOptions.button}`);
      },
      async up(upOptions) {
        recordedActions.push(`up:${upOptions.button}`);
      },
      async wheel(deltaX, deltaY) {
        recordedActions.push(`wheel:${deltaX},${deltaY}`);
      },
    },
  };
}

test('cellCenterToViewportPx maps cell indices to pixel centers and rejects invalid bounds', () => {
  assert.deepEqual(cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 0, 0), { x: 16.5, y: 29 });
  assert.deepEqual(cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 10, 5), { x: 106.5, y: 119 });
  assert.deepEqual(cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 99, 29), { x: 907.5, y: 551 });

  const invalidCalls = [
    () => cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, -1, 0),
    () => cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 100, 0),
    () => cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 0, -1),
    () => cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 0, 30),
    () => cellCenterToViewportPx(SAMPLE_TERMINAL_STATE, 1.5, 2),
    () => cellCenterToViewportPx({ ...SAMPLE_TERMINAL_STATE, cellWidthPx: 0 }, 0, 0),
  ];
  for (const invokeInvalid of invalidCalls) {
    assert.throws(invokeInvalid, RangeError);
  }
});

test('pointer helpers emit click, drag, hover-move, and wheel sequences at cell centers', async () => {
  const recordedActions = [];
  const fakePage = createFakePlaywrightPage(recordedActions);
  await clickCell(fakePage, SAMPLE_TERMINAL_STATE, 10, 5, {
    button: 'right',
    modifiers: ['Shift', 'Alt'],
    clickCount: 2,
  });
  await dragAcrossCells(
    fakePage,
    SAMPLE_TERMINAL_STATE,
    { column: 1, row: 2 },
    { column: 3, row: 2 },
    { modifiers: ['Alt'], steps: 3 },
  );
  await movePointerAcrossCells(
    fakePage,
    SAMPLE_TERMINAL_STATE,
    { column: 0, row: 0 },
    { column: 2, row: 0 },
    { steps: 2 },
  );
  await wheelAtCell(fakePage, SAMPLE_TERMINAL_STATE, 4, 1, 0, 100);
  assert.deepEqual(recordedActions, [
    'keyDown:Shift',
    'keyDown:Alt',
    'click:106.5,119:right:2',
    'keyUp:Alt',
    'keyUp:Shift',
    'move:25.5,65:1',
    'keyDown:Alt',
    'down:left',
    'move:43.5,65:3',
    'up:left',
    'keyUp:Alt',
    'move:16.5,29:1',
    'move:34.5,29:2',
    'move:52.5,47:1',
    'wheel:0,100',
  ]);
});

test('clickCell releases held modifiers in reverse order when Playwright click throws', async () => {
  const failureActions = [];
  const failingPage = createFakePlaywrightPage(failureActions, { shouldFailClick: true });
  await assert.rejects(() =>
    clickCell(failingPage, SAMPLE_TERMINAL_STATE, 2, 2, { modifiers: ['Shift', 'Control'] }),
  );
  assert.deepEqual(failureActions, [
    'keyDown:Shift',
    'keyDown:Control',
    'click:34.5,65:left:1',
    'keyUp:Control',
    'keyUp:Shift',
  ]);
});
