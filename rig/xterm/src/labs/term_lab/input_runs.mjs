/** The runs that read, ask and copy: pastes, typed keys, colors, the clipboard. */

import { createLookStep, createPressStep, createRun, FULL_MODES, PRESSED } from './run_parts.mjs';

export const INPUT_SCENARIO_SUMMARIES = Object.freeze({
  paste: 'A paste arrives as one event, and typed keys stay keys',
  drain: 'Keys typed ahead are thrown away, and Ctrl+Q among them quits',
  background: 'The background color, or nothing where the terminal does not answer',
  'background-typing': 'Keys typed while waiting for the color arrive in order',
  'background-late': 'A late answer is swallowed and still reported',
  clipboard: 'Copying through the terminal, where it and tmux let it',
  'clipboard-refused': 'A copy that cannot work writes nothing',
  'clipboard-tools': 'Copying with the system\'s own tool',
});

/** What `c` copies for each name of `--clipboard-text`. */
export const COPIED_TEXTS = Object.freeze({
  lines: 'term_lab copy: é 界 🦀\nand a second line', accent: 'é', letter: 'a',
  blank: 'term_lab copy: a blank line\n\nand one at the end\n',
});

/** What the proof of `pbcopy` copies. The proof of PowerShell copies each text. */
const PBCOPY_TEXT_NAMES = Object.freeze(['lines', 'accent', 'letter']);

const LONG_TEXT = Array.from(
  { length: 120 }, (_, index) => `${String(index).padStart(3, '0')} é 界 a line of a long paste`).join('\n');

/** Under the 1,024 bytes that one read takes on Linux. */
const ONE_READ_TEXT = LONG_TEXT.split('\n').slice(0, 25).join('\n');

/** Keys that mean nothing to the lab: one fewer than the shortest paste. */
const TYPED_KEYS = 'fghijkl';

const FENCE = createPressStep('F2', { kind: 'fence' });
const paste = (text) => ({
  action: 'paste', value: text, until: { kind: 'event', event: { kind: 'Paste' } },
});
const type = (keys, until = null) => ({ action: 'type', value: keys, until });
/** Looks once the frame after a copy is shown, and at each clipboard named. */
const lookAtCopy = (clipboards, key = 'c') => ({ ...createLookStep('copied', { last_event: `Char('${key}')` }), clipboards });
const setVariables = (...assignments) => assignments.flatMap((assignment) => ['--environment', assignment]);
/** Over SSH only the terminal is asked, so no tool of this machine is started. */
const REMOTE_SESSION = setVariables('SSH_TTY=lab');

/** With whole pastes off, every terminal types a paste. */
const createPasteAsKeysRun = (name, text) => createRun(name, {
  args: ['--without', 'paste', '--paste-gap', '2000'],
  modes: { ...FULL_MODES, paste: false },
  steps: [paste(text), FENCE, createPressStep('q')],
});

/**
 * Fails on Linux, where what is past the first 1,024 waiting bytes arrives only
 * with new input (ATK-91). No scenario lists it. The repair puts this text back
 * into `paste-as-keys` on Linux.
 */
export const PASTE_AS_KEYS_BEYOND_ONE_READ_RUN = createPasteAsKeysRun('paste-as-keys-beyond-one-read', LONG_TEXT);

function listPasteRuns({ platform }) {
  // The Windows console takes seven characters at once, as a short paste does.
  const typeKeys = platform === 'windows' ? { ...type(TYPED_KEYS), action: 'paste' } : type(TYPED_KEYS);
  return [
    // Their texts have a c, which as a key would start a clipboard tool.
    createRun('paste', {
      args: REMOTE_SESSION,
      steps: [
        paste('one line'), paste('first line\nsecond line\n\nfourth line'), paste('é ñ 界 你好 ─ ü'),
        // Windows types a capital with Shift, which is no event and must not cut the paste.
        paste('A Big Dog Ran Far'),
        typeKeys, FENCE, createPressStep('q'),
      ],
    }),
    createRun('paste-emoji', {
      args: REMOTE_SESSION, steps: [paste('a crab 🦀 and its text'), FENCE, createPressStep('q')],
    }),
    // Where a paste arrives as keys, a busy machine may pause for longer than an app would wait.
    createRun('paste-long', { args: ['--paste-gap', '2000'], steps: [paste(LONG_TEXT), FENCE, createPressStep('q')] }),
    // Shorter on Linux, see PASTE_AS_KEYS_BEYOND_ONE_READ_RUN.
    createPasteAsKeysRun('paste-as-keys', platform === 'linux' ? ONE_READ_TEXT : LONG_TEXT),
  ];
}

/**
 * What the lab counts once f, Ctrl+Q and g have all arrived. It counts bytes, or
 * on Windows half the console records.
 */
function countForceQuitKeys({ terminal, platform, tmux }) {
  // The console also has a press and a release of Ctrl.
  if (platform === 'windows') return 4;
  // iTerm2 itself has the lab's keyboard flags, so Ctrl+Q is eight bytes.
  return terminal === 'iterm2' && tmux === 'none' ? 10 : 3;
}

function listDrainRuns(configuration) {
  const createArgs = (count) => ['--drain-after', String(count)];
  const waitForKeys = createPressStep('d', { kind: 'drain_waiting' });
  const drained = { kind: 'drained' };
  return [
    createRun('drain', {
      args: createArgs(3), steps: [waitForKeys, type('fgh', drained), createPressStep('i', PRESSED), createLookStep('drained', { last_event: "Char('i')" }), createPressStep('q')],
    }),
    // The lab ends by itself, and the key after Ctrl+Q does not reach the shell.
    createRun('drain-force-quit', {
      args: createArgs(countForceQuitKeys(configuration)),
      steps: [waitForKeys, createPressStep('f'), createPressStep('Control+q'), createPressStep('g', drained)],
    }),
  ];
}

/** Waits for as long as it takes where an answer is known to come. */
const waitForAnswer = (measured, milliseconds) => (
  measured.background_color.answered ? ['--background-wait', String(milliseconds)] : []);

const BACKGROUND_RUN_LISTS = Object.freeze({
  background: (configuration, measured) => [createRun('background', {
    args: ['--ask-background', ...waitForAnswer(measured, 10_000)],
    steps: [createPressStep('b', { kind: 'background', phase: 'again' }), FENCE, createPressStep('q')],
  })],
  'background-typing': () => [createRun('background-typing', {
    args: ['--background-wait', '2000'],
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background_query', phase: 'again' }),
      type('fgh'), createPressStep('Escape', { kind: 'event', event: { code: 'Esc' } }), FENCE, createPressStep('q'),
    ],
  })],
  'background-late': () => [createRun('background-late', {
    steps: [
      { action: 'hold-background', value: 500 },
      createPressStep('b', { kind: 'background', phase: 'late' }), FENCE, createPressStep('q'),
    ],
  })],
});

/** The form of OSC 52 that gets through, or `null` where tmux lets none. */
function findOsc52Form({ tmux }) {
  return { none: 'osc52-plain', stock: null, full: 'osc52-both', 'cc-stock': 'osc52-plain', 'cc-full': 'osc52-both' }[tmux];
}

const createCopy = (routes, overrides) => ({
  routes, route: null, delivery: null, failures: [], error: null, ...overrides,
});
const BLOCKED_COPY = createCopy([], { error: 'tmux does not let an app set the clipboard' });
const sentCopy = (route) => createCopy([route], { route, delivery: 'sent-unconfirmed' });

const TOO_LONG = 'OSC 52 takes 74000 bytes and the text has 74001';
const refusedCopy = (route) => (route === null ? BLOCKED_COPY : createCopy([route], {
  failures: [TOO_LONG], error: `Could not set the clipboard: ${TOO_LONG}`,
}));

/** Every clipboard that can be seen in a configuration, holding `text` or `null`. */
function nameClipboards({ terminal, tmux }, text) {
  if (terminal === 'orca') return {};
  return { [terminal === 'iterm2' ? 'system' : 'terminal']: text, ...(tmux === 'none' ? {} : { tmux: text }) };
}

const COPY = createPressStep('c', { kind: 'clipboard' });

function createCopyRun(name, configuration, overrides) {
  const form = findOsc52Form(configuration);
  const text = form === null ? null : COPIED_TEXTS.lines;
  return createRun(name, {
    args: [...REMOTE_SESSION, '--log-output'],
    steps: [COPY, lookAtCopy(nameClipboards(configuration, text)), createPressStep('q')],
    copies: [form === null ? BLOCKED_COPY : sentCopy(form)],
    ...overrides,
  });
}

function listClipboardRuns(configuration) {
  if (configuration.terminal !== 'iterm2') return [createCopyRun('clipboard', configuration)];
  // iTerm2 leaves the clipboard alone until its own setting allows it, and tmux does not know.
  const refused = { ...nameClipboards(configuration, COPIED_TEXTS.lines), system: null };
  const isBlocked = findOsc52Form(configuration) === null;
  return [
    createCopyRun('clipboard-not-allowed', configuration, isBlocked ? {} : {
      // Without tmux, the answer to a color question shows that iTerm2 has read the copy.
      steps: [COPY, createPressStep('b', { kind: 'background', phase: 'again' }), lookAtCopy(refused, 'b'), createPressStep('q')],
    }),
    createCopyRun('clipboard-allowed', configuration, { isClipboardAllowed: true }),
  ];
}

function listRefusedRuns(configuration) {
  const form = findOsc52Form(configuration);
  const copyTooLong = createPressStep('C', { kind: 'clipboard' });
  return [createRun('clipboard-refused', {
    args: [...REMOTE_SESSION, '--log-output'],
    steps: [
      ...(form === null ? [COPY] : []), copyTooLong, lookAtCopy(nameClipboards(configuration, null), 'C'), createPressStep('q'),
    ],
    copies: [...(form === null ? [BLOCKED_COPY] : []), refusedCopy(form)],
  })];
}

/** A session on this machine, wherever the harness itself was started from. */
const LOCAL_SESSION = setVariables('SSH_CONNECTION=', 'SSH_CLIENT=', 'SSH_TTY=', 'WSL_DISTRO_NAME=');

function createToolRun(name, configuration, tool, overrides) {
  const form = findOsc52Form(configuration);
  return createRun(name, {
    copies: [createCopy([tool, ...(form === null ? [] : [form])], { route: tool, delivery: 'confirmed' })],
    ...overrides,
  });
}

/** The machine's own tool, whose text is read back from the machine's clipboard. */
function listRealToolRuns(configuration, tool, textNames) {
  return textNames.map((name) => createToolRun(`clipboard-tool-${name}`, configuration, tool, {
    args: [...LOCAL_SESSION, '--clipboard-text', name],
    steps: [COPY, lookAtCopy({ system: COPIED_TEXTS[name] }), createPressStep('q')],
  }));
}

/** Stand-ins for the tools of a person's own machine, whose clipboard nothing here touches. */
function listStubToolRuns(configuration) {
  const createStubRun = (tool, toolArguments, variables = []) => createToolRun(
    `clipboard-tool-${tool}`, configuration, tool, {
      args: ['--stub-tools', ...LOCAL_SESSION, ...setVariables(...variables)],
      steps: [COPY, lookAtCopy({ terminal: null }), createPressStep('q')],
      stubTool: { name: tool, arguments: toolArguments, text: COPIED_TEXTS.lines },
    });
  if (configuration.platform === 'macos') return [createStubRun('pbcopy', [])];
  const x11Run = createStubRun('xclip', ['-selection', 'clipboard', '-in'], ['WAYLAND_DISPLAY=', 'DISPLAY=:0']);
  x11Run.copies[0].routes.splice(1, 0, 'xsel');
  return [createStubRun('wl-copy', [], ['WAYLAND_DISPLAY=wayland-0', 'DISPLAY=']), x11Run];
}

function listToolRuns(configuration) {
  if (configuration.platform === 'windows') {
    return listRealToolRuns(configuration, 'powershell.exe', Object.keys(COPIED_TEXTS));
  }
  // The machine behind iTerm2 is a virtual one, made for these runs.
  return configuration.terminal === 'iterm2'
    ? listRealToolRuns(configuration, 'pbcopy', PBCOPY_TEXT_NAMES) : listStubToolRuns(configuration);
}

export const INPUT_RUN_LISTS = Object.freeze({
  paste: listPasteRuns,
  drain: listDrainRuns,
  ...BACKGROUND_RUN_LISTS,
  clipboard: listClipboardRuns,
  'clipboard-refused': listRefusedRuns,
  'clipboard-tools': listToolRuns,
});
