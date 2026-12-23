/** Counts the process's live timers, so a test can prove a module leaves none behind. */
export function countActiveTimers() {
  return process.getActiveResourcesInfo().filter((resource) => resource === 'Timeout').length;
}
