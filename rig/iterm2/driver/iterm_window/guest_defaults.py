"""Saving and restoring the guest defaults a test run changes: the iTerm2
preferences, the scroll direction and the desktop-click setting."""

from __future__ import annotations

from dataclasses import dataclass
import shlex

from driver.cli_args import DriverRuntimeError
from driver.guest_scripts import ACTIVATE_SETTINGS_BINARY
from driver.tart_vm import TartVmSession


@dataclass(frozen=True)
class GuestDefaultsBackup:
    """Tracks original guest iTerm2 plist, scroll direction, and Sequoia desktop-click state."""

    plist_backup_guest_path: str
    had_swipe_direction: bool
    is_natural_swipe_direction: bool
    had_click_show_desktop: bool = False
    is_click_show_desktop_enabled: bool = True


def _copy_guest_preference_backup(vm: TartVmSession) -> str:
    """Copies original preferences without clobbering a retained recovery file."""
    path = "/tmp/tuikit_iterm2_plist_backup.plist"
    quoted_path = shlex.quote(path)
    result = vm.exec_guest(
        f"if test -e {quoted_path} || test -L {quoted_path}; then exit 73; fi\n"
        f"cp ~/Library/Preferences/com.googlecode.iterm2.plist {quoted_path}",
        should_check=False,
    )
    if result.returncode == 73:
        raise DriverRuntimeError(
            f"Retained guest iTerm2 preferences backup found at '{path}'.",
            f"Inside the guest, recover with: defaults import com.googlecode.iterm2 {quoted_path}. "
            "Remove the saved backup only after successful recovery, then retry.",
        )
    if result.returncode != 0:
        raise DriverRuntimeError("Could not save original guest iTerm2 preferences.", result.stderr.strip())
    return path


def backup_guest_defaults(vm: TartVmSession) -> GuestDefaultsBackup:
    """Snapshots iTerm2 plist, scroll direction, and Sequoia wallpaper-click setting."""
    backup_path = _copy_guest_preference_backup(vm)
    swipe_process = vm.exec_guest("defaults read -g com.apple.swipescrolldirection", should_check=False)
    had_swipe_direction = swipe_process.returncode == 0
    is_natural_swipe_direction = (
        swipe_process.stdout.strip() in ("1", "true", "TRUE", "YES") if had_swipe_direction else True
    )
    desktop_process = vm.exec_guest(
        "defaults read com.apple.WindowManager EnableStandardClickToShowDesktop",
        should_check=False,
    )
    had_click_show_desktop = desktop_process.returncode == 0
    is_click_show_desktop_enabled = (
        desktop_process.stdout.strip() in ("1", "true", "TRUE", "YES")
        if had_click_show_desktop
        else True
    )
    vm.exec_guest(
        f"defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false && "
        f"{ACTIVATE_SETTINGS_BINARY} -u 2>/dev/null || true",
        should_check=False,
    )
    return GuestDefaultsBackup(
        backup_path,
        had_swipe_direction,
        is_natural_swipe_direction,
        had_click_show_desktop,
        is_click_show_desktop_enabled,
    )


def _build_global_restore_script(backup: GuestDefaultsBackup) -> str:
    """Builds independent global cleanup attempts while retaining any failure."""
    swipe_flag = "true" if backup.is_natural_swipe_direction else "false"
    swipe_restore = (
        f"defaults write -g com.apple.swipescrolldirection -bool {swipe_flag}"
        if backup.had_swipe_direction
        else "defaults delete -g com.apple.swipescrolldirection 2>/dev/null || true"
    )
    desktop_flag = "true" if backup.is_click_show_desktop_enabled else "false"
    desktop_restore = (
        f"defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool {desktop_flag}"
        if backup.had_click_show_desktop
        else "defaults delete com.apple.WindowManager EnableStandardClickToShowDesktop 2>/dev/null || true"
    )
    return "\n".join([
        "global_restore_status=0",
        f"{swipe_restore} || global_restore_status=$?",
        f"{desktop_restore} || global_restore_status=$?",
        "killall cfprefsd 2>/dev/null || true",
        f"{ACTIVATE_SETTINGS_BINARY} -u 2>/dev/null || global_restore_status=$?",
    ])


def restore_guest_defaults(vm: TartVmSession, backup: GuestDefaultsBackup) -> None:
    """Restores defaults and removes the plist backup once it imports.

    A failed import keeps the backup for manual recovery and raises.

    Global cleanup is attempted independently even when the iTerm2 import fails.
    """
    quoted_backup = shlex.quote(backup.plist_backup_guest_path)
    restore_command = "\n".join([
        "killall -9 iTerm2 2>/dev/null || true",
        "killall -9 iTermServer 2>/dev/null || true",
        "preference_restore_status=0",
        # A coherent import updates the daemon cache as well as the file.
        f"if test -f {quoted_backup} && defaults import com.googlecode.iterm2 {quoted_backup}; then",
        f"  rm -f {quoted_backup} || preference_restore_status=$?",
        "else",
        "  preference_restore_status=$?",
        "fi",
        _build_global_restore_script(backup),
        'if [ "$preference_restore_status" -ne 0 ]; then exit "$preference_restore_status"; fi',
        'exit "$global_restore_status"',
    ])
    vm.exec_guest(restore_command, should_check=True)


def set_guest_natural_scrolling(vm: TartVmSession, is_enabled: bool) -> None:
    """Sets macOS global `com.apple.swipescrolldirection` and activates it immediately."""
    flag = "true" if is_enabled else "false"
    vm.exec_guest(f"defaults write -g com.apple.swipescrolldirection -bool {flag} && {ACTIVATE_SETTINGS_BINARY} -u")
