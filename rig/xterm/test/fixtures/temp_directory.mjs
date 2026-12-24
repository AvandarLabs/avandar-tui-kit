import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/**
 * Runs `callback` with a fresh temporary directory named after `prefix`, then
 * removes the directory whether the callback resolves or throws.
 */
export function withTempDirectory(prefix, callback) {
  const directoryPath = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  return Promise.resolve()
    .then(() => callback(directoryPath))
    .finally(() => {
      fs.rmSync(directoryPath, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 });
    });
}
