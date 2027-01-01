/** Where the repository is, for modules that may not load the harness. */

import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** Absolute path of the repository, which recorded paths are relative to. */
export const REPOSITORY_ROOT = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)), '..', '..', '..',
);
