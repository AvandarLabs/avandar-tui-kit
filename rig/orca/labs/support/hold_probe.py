"""Holds one stopped capability probe before its background color query.

Run by lldb for probe_hold.mjs. `hold_probe <pid>` attaches, lets the probe run
to the entry of its last section, where every earlier query has its answer and
no deadline is running, and prints `HELD <function>`. A line on stdin detaches,
which lets it go on, and prints `RELEASED`. `NOHOLD <reason>` means it failed.
"""

import sys

import lldb

# Nothing of this section has started at its entry: no query, window or timeout.
BOUNDARY_FUNCTION = "run_background_color_section"
MODULE_NAME = "capability_probe"


def report(*words):
    print(*words, flush=True)


def hold_probe(debugger, command, _result, _internal):
    debugger.SetAsync(False)
    target = debugger.CreateTarget("")
    error = lldb.SBError()
    process = target.AttachToProcessWithID(debugger.GetListener(), int(command), error)
    if not error.Success():
        report("NOHOLD", "could not attach:", error.GetCString())
        return
    if target.BreakpointCreateByName(BOUNDARY_FUNCTION, MODULE_NAME).GetNumLocations() != 1:
        report("NOHOLD", "the probe has no single place to hold it")
        return
    process.Continue()
    thread = process.GetSelectedThread()
    if process.GetState() != lldb.eStateStopped or thread.GetStopReason() != lldb.eStopReasonBreakpoint:
        report("NOHOLD", "the probe did not reach the hold")
        return
    report("HELD", thread.GetFrameAtIndex(0).GetFunctionName())
    # lldb replaces sys.stdin with its own.
    if sys.__stdin__.readline() == "release\n" and process.Detach().Success():
        report("RELEASED")
    else:
        report("NOHOLD", "the probe was not released")


def __lldb_init_module(debugger, _namespace):
    debugger.HandleCommand("command script add -o -f hold_probe.hold_probe hold_probe")
