/*
 * `<pid-file> <program> [args...]` writes its process ID and becomes the
 * program, stopped before that program's first instruction. A proof group
 * starts its probes this way, so a debugger can attach before they run
 * (probe_hold.mjs).
 */

#include <spawn.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

extern char **environ;

int main(int argc, char **argv) {
  if (argc < 3) {
    fprintf(stderr, "usage: <pid-file> <program> [args...]\n");
    return 2;
  }
  FILE *pid_file = fopen(argv[1], "w");
  if (pid_file == NULL || fprintf(pid_file, "%d\n", getpid()) < 0 || fclose(pid_file) != 0) {
    perror(argv[1]);
    return 1;
  }
  posix_spawnattr_t attributes;
  int error = posix_spawnattr_init(&attributes);
  if (error == 0) {
    error = posix_spawnattr_setflags(&attributes, POSIX_SPAWN_SETEXEC | POSIX_SPAWN_START_SUSPENDED);
  }
  if (error == 0) {
    error = posix_spawn(NULL, argv[2], NULL, &attributes, argv + 2, environ);
  }
  fprintf(stderr, "%s: %s\n", argv[2], strerror(error));
  return 1;
}
