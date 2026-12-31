/** A scenario descriptor that applies everywhere, with `overrides` on top. */
export function createSampleScenario(overrides = {}) {
  return {
    summary: 'A sample scenario',
    isInAll: true,
    tmux: ['none', 'stock', 'full'],
    platforms: ['linux', 'macos', 'windows'],
    run: async () => ({ scenario: 'sample' }),
    ...overrides,
  };
}

/** A lab as the registry returns it, with `overrides` on top. */
export function createSampleLab(name, overrides = {}) {
  return {
    name,
    package: 'sample-package',
    features: [],
    summary: 'A sample lab',
    defaultScenario: 'all',
    timeoutMs: 20000,
    scenarios: { first: createSampleScenario() },
    ci: { scenario: 'all', tmux: ['none', 'stock', 'full'] },
    baselineFor: () => null,
    ...overrides,
  };
}
