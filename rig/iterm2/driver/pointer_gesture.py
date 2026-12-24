"""Pointer gestures that hold modifier keys, ordered by what the guest reports.

The VM's keyboard and pointer are separate devices, so macOS does not keep the
order in which VNC sent a key and a click: either can overtake the other. A
modified gesture therefore waits for the guest on both sides, first until the
modifiers are down and then until the button is up.
"""

from __future__ import annotations

from collections.abc import Sequence

from driver.tart_vm import GUEST_SHARED_ROOT, TartVmSession
from driver.vnc_input import (
    CG_FLAGS_SCRIPT_NAME, LEFT_MOUSE_UPS_SCRIPT_NAME, ModifierMap, VncController,
    build_modifier_down_tokens, build_modifier_up_tokens,
)
from driver.wait_helpers import poll_until


def _query_guest_input_state(vm: TartVmSession, script_name: str) -> str:
    return vm.exec_guest(f'python3 "{GUEST_SHARED_ROOT}/{script_name}"', 10.0).stdout.strip()


def wait_for_guest_modifier_flags(vm: TartVmSession, flag_mask: int, timeout_seconds: float) -> None:
    """Waits until CoreGraphics reports every modifier in `flag_mask` as held."""
    def _are_modifiers_down() -> bool | None:
        flags = int(_query_guest_input_state(vm, CG_FLAGS_SCRIPT_NAME), 16)
        return True if flags & flag_mask == flag_mask else None

    poll_until(_are_modifiers_down, timeout_seconds, "guest CoreGraphics modifier state")


def _read_left_mouse_up_count(vm: TartVmSession) -> int:
    return int(_query_guest_input_state(vm, LEFT_MOUSE_UPS_SCRIPT_NAME))


def run_pointer_gesture(
    vm: TartVmSession,
    vnc: VncController,
    gesture_tokens: Sequence[str],
    held_keys: Sequence[str],
    modifiers: ModifierMap,
    timeout_seconds: float,
) -> None:
    """Runs one left-button gesture while the guest itself sees `held_keys` as down.

    Without `held_keys` the tokens are sent as they are.
    """
    if not held_keys:
        vnc.run_tokens(gesture_tokens)
        return
    initial_up_count = _read_left_mouse_up_count(vm)
    try:
        vnc.run_tokens(build_modifier_down_tokens(held_keys))
        wait_for_guest_modifier_flags(vm, modifiers.build_flag_mask_from_keys(held_keys), timeout_seconds)
        vnc.run_tokens(gesture_tokens)
        poll_until(
            lambda: True if _read_left_mouse_up_count(vm) > initial_up_count else None,
            timeout_seconds,
            "guest left button release under held modifiers",
        )
    finally:
        vnc.run_tokens(build_modifier_up_tokens(held_keys))
