"""Embedded macOS guest Python scripts staged over VirtioFS for CoreGraphics, PTY, and plist updates."""

from __future__ import annotations

# macOS framework helper that applies updated user defaults immediately without logout.
ACTIVATE_SETTINGS_BINARY = (
    "/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings"
)

# Guest Python script querying on-screen iTerm2 windows via CoreGraphics.
CG_WINDOWS_SCRIPT = """import ctypes, json, plistlib
core_graphics = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
core_foundation = ctypes.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
core_graphics.CGWindowListCopyWindowInfo.argtypes = [ctypes.c_uint32, ctypes.c_uint32]
core_graphics.CGWindowListCopyWindowInfo.restype = ctypes.c_void_p
core_foundation.CFPropertyListCreateData.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_long, ctypes.c_ulong, ctypes.c_void_p]
core_foundation.CFPropertyListCreateData.restype = ctypes.c_void_p
core_foundation.CFDataGetLength.argtypes = [ctypes.c_void_p]
core_foundation.CFDataGetLength.restype = ctypes.c_long
core_foundation.CFDataGetBytePtr.argtypes = [ctypes.c_void_p]
core_foundation.CFDataGetBytePtr.restype = ctypes.c_void_p
window_array = core_graphics.CGWindowListCopyWindowInfo(1 | 16, 0)
plist_data = core_foundation.CFPropertyListCreateData(None, window_array, 100, 0, None)
raw_bytes = ctypes.string_at(core_foundation.CFDataGetBytePtr(plist_data), core_foundation.CFDataGetLength(plist_data))
iterm_windows = [entry for entry in plistlib.loads(raw_bytes) if entry.get("kCGWindowOwnerName") == "iTerm2"]
print(json.dumps(iterm_windows))
"""

# Guest Python script printing the main display mode's pixel and point widths as JSON.
CG_DISPLAY_MODE_SCRIPT = """import ctypes, json
core_graphics = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
core_graphics.CGMainDisplayID.restype = ctypes.c_uint32
core_graphics.CGDisplayCopyDisplayMode.argtypes = [ctypes.c_uint32]
core_graphics.CGDisplayCopyDisplayMode.restype = ctypes.c_void_p
for name in ("CGDisplayModeGetPixelWidth", "CGDisplayModeGetWidth"):
    getattr(core_graphics, name).argtypes = [ctypes.c_void_p]
    getattr(core_graphics, name).restype = ctypes.c_size_t
display_mode = core_graphics.CGDisplayCopyDisplayMode(core_graphics.CGMainDisplayID())
print(json.dumps({
    "pixelWidth": core_graphics.CGDisplayModeGetPixelWidth(display_mode),
    "pointWidth": core_graphics.CGDisplayModeGetWidth(display_mode),
}))
"""

# Guest Python wrapper running inside the iTerm2/tmux PTY and recording DECRQM teardown state.
PTY_RUNNER_SCRIPT = """import fcntl, json, os, re, select, struct, subprocess, sys, termios, time, tty

launch_spec = json.loads(open(sys.argv[1], encoding="utf-8").read())
next_palette_index = 16
# What the fences proved, and everything they sent and read, which is what diagnoses a lost reply.
fence_round_trips, fence_events, dropped_event_count = [], [], 0

def trace_fence(phase, event, **details):
    global dropped_event_count
    # Wall time lines up with other logs; order is only safe on the monotonic clock.
    happened_at, monotonic_at = time.time(), time.monotonic()
    if len(fence_events) < 200:
        fence_events.append({"phase": phase, "event": event, "at": happened_at, "monotonic": monotonic_at, **details})
    else:
        dropped_event_count += 1
    return happened_at, monotonic_at

def write_exit_record(exit_code, signal_number=0, decrqm="", tmux_buffer=None, error=None):
    with open(launch_spec["exit_path"], "w", encoding="utf-8") as exit_file:
        fence_trace = {"events": fence_events, "droppedEvents": dropped_event_count}
        json.dump({"exitCode": exit_code, "signal": signal_number, "decrqm": decrqm, "tmuxBuffer": tmux_buffer, "error": error, "fences": fence_round_trips, "fenceTrace": fence_trace}, exit_file)

# One round trip to the outer terminal: tmux forwards a pane's palette query even while a
# redraw is pending, and the reply arrives behind every reply the terminal sent before it.
# tmux gives up on a slow reply, and has nobody to ask before its client attaches, so ask again.
def has_outer_round_trip(tty_fd, deadline, phase):
    global next_palette_index
    # The unfinished tail of what was read, and for each of its bytes the first index not yet queried when it was read.
    asked_at, reply_buffer, first_unasked, retry_at = {}, b"", [], 0.0
    while time.monotonic() < deadline:
        # Everything waiting is read before a query is written, so it cannot pass as that query's answer.
        if select.select([tty_fd], [], [], 0.05 if time.monotonic() < retry_at else 0)[0]:
            received = os.read(tty_fd, 1024)
            replied_at, replied_monotonic = trace_fence(phase, "reply", bytes=received.decode("latin1"))
            reply_buffer += received
            first_unasked += [next_palette_index] * len(received)
            judged_length = 0
            for reply in re.finditer(rb"\\x1b\\]4;(\\d+);rgb:[0-9a-fA-F]{1,4}(?:/[0-9a-fA-F]{1,4}){2}(?:\\x07|\\x1b\\\\)", reply_buffer):
                reply_index, judged_length = int(reply.group(1)), reply.end()
                if reply_index in asked_at and reply_index < first_unasked[reply.start()]:
                    fence_round_trips.append({"phase": phase, "replyIndex": reply_index, "askedIndices": list(asked_at), "askedAt": asked_at[reply_index][0], "repliedAt": replied_at, "askedMonotonic": asked_at[reply_index][1], "repliedMonotonic": replied_monotonic, "reply": reply.group(0).decode("latin1")})
                    return True
            reply_buffer, first_unasked = reply_buffer[judged_length:], first_unasked[judged_length:]
        elif retry_at <= time.monotonic() < deadline:
            asked_at[next_palette_index] = trace_fence(phase, "query", index=next_palette_index)
            os.write(tty_fd, b"\\x1b]4;%d;?\\x1b\\\\" % next_palette_index)
            next_palette_index += 1
            retry_at = time.monotonic() + launch_spec["outer_fence_retry_seconds"]
    return False

def run_fence_round_trips(phase, round_trip_count):
    deadline = time.monotonic() + launch_spec["outer_fence_seconds"]
    tty_fd = os.open("/dev/tty", os.O_RDWR)
    saved_attributes = termios.tcgetattr(tty_fd)
    try:
        # The default would discard what is waiting, which the first query's read must trace.
        tty.setraw(tty_fd, termios.TCSANOW)
        return all(has_outer_round_trip(tty_fd, deadline, phase) for _ in range(round_trip_count))
    finally:
        termios.tcsetattr(tty_fd, termios.TCSAFLUSH, saved_attributes)
        os.close(tty_fd)

def fence_outer_terminal(phase, round_trip_count):
    if not launch_spec.get("outer_fence_seconds"):
        return
    failure = "the outer terminal never answered a palette query sent through tmux"
    try:
        is_fenced = run_fence_round_trips(phase, round_trip_count)
    except (OSError, termios.error) as error:
        is_fenced, failure = False, "the %s fence could not use the terminal: %r" % (phase, error)
    if not is_fenced:
        write_exit_record(1, error=failure)
        sys.exit(1)

# tmux answers a pane's background query from what the outer terminal told it. Until then it
# drops the query and never answers it later, so ask again after each device reply that came
# without a whole color value before it.
def has_background_answer(tty_fd, deadline):
    color_pattern = rb"\\x1b\\]11;rgb:[0-9a-fA-F]{1,4}(?:/[0-9a-fA-F]{1,4}){2}(?:\\x07|\\x1b\\\\)"
    query, received = b"\\x1b]11;?\\x07\\x1b[c", b""
    os.write(tty_fd, query)
    while time.monotonic() < deadline:
        if not select.select([tty_fd], [], [], 0.05)[0]:
            continue
        received += os.read(tty_fd, 1024)
        device_reply = re.search(rb"\\x1b\\[\\?[0-9;]*c", received)
        if device_reply:
            if re.search(color_pattern, received[:device_reply.start()]):
                return True
            received = received[device_reply.end():]
            os.write(tty_fd, query)
    return False

def await_background():
    if not launch_spec.get("background_gate_seconds"):
        return
    failure = "no complete background color answer came through tmux"
    try:
        tty_fd = os.open("/dev/tty", os.O_RDWR)
        saved_attributes = termios.tcgetattr(tty_fd)
        try:
            tty.setraw(tty_fd, termios.TCSANOW)
            is_answered = has_background_answer(tty_fd, time.monotonic() + launch_spec["background_gate_seconds"])
        finally:
            termios.tcsetattr(tty_fd, termios.TCSADRAIN, saved_attributes)
            os.close(tty_fd)
    except (OSError, termios.error) as error:
        is_answered, failure = False, "the background wait could not use the terminal: %r" % (error,)
    if not is_answered:
        write_exit_record(1, error=failure)
        sys.exit(1)

if launch_spec.get("wait_cc_attach", False):
    try:
        tty_fd = os.open("/dev/tty", os.O_RDWR)
        saved_attributes = termios.tcgetattr(tty_fd)
        try:
            tty.setraw(tty_fd)
            deadline = time.monotonic() + 5.0
            while time.monotonic() < deadline:
                os.write(tty_fd, b"\\x1b]11;?\\x07\\x1b[c")
                reply_buffer = b""
                query_limit = time.monotonic() + 0.5
                while time.monotonic() < query_limit:
                    readable_fds, _, _ = select.select([tty_fd], [], [], 0.05)
                    if readable_fds:
                        reply_buffer += os.read(tty_fd, 1024)
                        if reply_buffer.endswith(b"c") and b"\\x1b[?" in reply_buffer:
                            break
                if b"rgb:" in reply_buffer and b"rgb:0000/0000/0000" not in reply_buffer:
                    break
                extra_fds, _, _ = select.select([tty_fd], [], [], 0.02)
                if extra_fds:
                    extra_bytes = os.read(tty_fd, 1024)
                    if b"rgb:" in extra_bytes and b"rgb:0000/0000/0000" not in extra_bytes:
                        break
            termios.tcflush(tty_fd, termios.TCIFLUSH)
        finally:
            termios.tcsetattr(tty_fd, termios.TCSADRAIN, saved_attributes)
            os.close(tty_fd)
    except OSError:
        pass

if launch_spec.get("pre_banner"):
    sys.stdout.write(launch_spec["pre_banner"])
    sys.stdout.flush()

row_count, column_count = 30, 100
try:
    packed_window_size = fcntl.ioctl(0, termios.TIOCGWINSZ, struct.pack("HHHH", 0, 0, 0, 0))
    row_count, column_count, _, _ = struct.unpack("HHHH", packed_window_size)
except OSError:
    pass

tmux_version = None
if launch_spec.get("tmux_sock"):
    version_process = subprocess.run([launch_spec["tmux_bin"], "-S", launch_spec["tmux_sock"], "display-message", "-p", "tmux #{version}"], capture_output=True, text=True)
    if version_process.returncode == 0:
        tmux_version = version_process.stdout.strip()

with open(launch_spec["meta_path"], "w", encoding="utf-8") as metadata_file:
    json.dump({"rows": row_count or 30, "cols": column_count or 100, "tmuxVersion": tmux_version}, metadata_file)

# The shared folder lost appends when a supervised lab and its child wrote one log. That
# was measured, and the exact trigger is unknown. Such a lab therefore logs to the guest's
# own disk, and this process alone writes the shared copy.
def copy_log(source, target_file, offset, is_final):
    if not os.path.exists(source):
        return offset
    with open(source, "rb") as source_file:
        source_file.seek(offset)
        data = source_file.read()
    # The host reads whole lines only, and a line may still be on its way.
    length = len(data) if is_final else data.rfind(b"\\n") + 1
    target_file.write(data[:length])
    target_file.flush()
    return offset + length

def has_exited(process):
    try:
        process.wait(timeout=0.02)
    except subprocess.TimeoutExpired:
        return False
    return True

def run_and_relay_log(command, source, target):
    # The guest's disk outlives a boot, and session names repeat.
    for stale_path in (source, source + ".ready"):
        if os.path.exists(stale_path):
            os.remove(stale_path)
    with open(target, "wb") as target_file:
        process = subprocess.Popen(command)
        offset, is_running, is_relayed_ready = 0, True, False
        while is_running:
            is_running = not has_exited(process)
            # Looked at before the copy, so the shared log has what readiness promises.
            is_ready = os.path.exists(source + ".ready")
            offset = copy_log(source, target_file, offset, not is_running)
            if is_ready and not is_relayed_ready:
                with open(target + ".ready", "w", encoding="utf-8") as ready_file:
                    ready_file.write("ready")
                is_relayed_ready = True
    return process

def run_program(command):
    log_relay = launch_spec.get("log_relay")
    if not log_relay:
        return subprocess.run(command)
    return run_and_relay_log(command, log_relay["source"], log_relay["target"])

# The first reply proves tmux has parsed every attach reply, the second that the redraws
# those scheduled are done: from here on tmux forwards what the program writes.
fence_outer_terminal("before", 2)
await_background()
child_process = run_program([launch_spec["program_path"], *launch_spec["program_args"]])
exit_code = child_process.returncode if child_process.returncode >= 0 else 128 + (-child_process.returncode)
signal_number = -child_process.returncode if child_process.returncode < 0 else 0

raw_decrqm_reply = ""
if launch_spec.get("query_decrqm", True):
    try:
        tty_fd = os.open("/dev/tty", os.O_RDWR)
        saved_attributes = termios.tcgetattr(tty_fd)
        try:
            tty.setraw(tty_fd)
            os.write(tty_fd, b"\\x1b[?1000$p\\x1b[?1002$p\\x1b[?1003$p\\x1b[?1006$p\\x1b[?2004$p\\x1b[?1004$p\\x1b[c")
            reply_buffer = b""
            deadline = time.monotonic() + 2.0
            while time.monotonic() < deadline:
                readable_fds, _, _ = select.select([tty_fd], [], [], 0.05)
                if readable_fds:
                    reply_buffer += os.read(tty_fd, 1024)
                    if reply_buffer.endswith(b"c") and b"$y" in reply_buffer:
                        break
            raw_decrqm_reply = reply_buffer.decode("latin1")
        finally:
            termios.tcsetattr(tty_fd, termios.TCSADRAIN, saved_attributes)
            os.close(tty_fd)
    except OSError:
        pass

tmux_buffer = None
if launch_spec.get("tmux_sock"):
    buffer_process = subprocess.run([launch_spec["tmux_bin"], "-S", launch_spec["tmux_sock"], "show-buffer"], capture_output=True, text=True)
    tmux_buffer = buffer_process.stdout if buffer_process.returncode == 0 else None

# tmux discards unwritten output when its client exits, so leave only once iTerm2 has it all.
fence_outer_terminal("after", 1)
write_exit_record(exit_code, signal_number, raw_decrqm_reply, tmux_buffer)
"""

# Guest Python script updating iTerm2 user preferences before opening a session.
ITERM_PREFERENCES_UPDATER_SCRIPT = f"""import json, os, plistlib, sys
with open(sys.argv[1], encoding="utf-8") as config_file:
    config = json.load(config_file)
plist_path = os.path.expanduser("~/Library/Preferences/com.googlecode.iterm2.plist")
with open(plist_path, "rb") as plist_file:
    data = plistlib.load(plist_file)
data.update({{
    "SUEnableAutomaticChecks": False, "SUHasLaunchedBefore": True, "PromptOnQuit": False,
    "OnlyWhenMoreTabs": False, "NSQuitAlwaysKeepsWindows": False, "EnableRendezvous": False,
    "OpenArrangementAtStartup": False, "OpenNoWindowsAtStartup": True,
    "AutoHideTmuxClientSession": True, "AllowClipboardAccess": bool(config["allow_clipboard"]),
    "CopySelection": bool(config["copy_selection"]),
}})
for bookmark in data.get("New Bookmarks", []):
    bookmark["Columns"], bookmark["Rows"] = int(config["cols"]), int(config["rows"])
    bookmark["Option Key Sends"] = int(config["option_sends"])
    bookmark["Right Option Key Sends"] = int(config["option_sends"])
with open(plist_path, "wb") as plist_file:
    plistlib.dump(data, plist_file)
"""
