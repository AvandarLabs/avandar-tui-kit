//! Which of selection and forwarding wins a pane event.

use crate::common::pane::create_pane_request;
use crossterm::event::KeyModifiers;
use ratatui_mouse::{
    MouseEncoding, MouseSettings, MouseTracking, PressRoute, WheelRoute, press_route, wheel_route,
};

#[test]
fn routing_priority_selects_before_forwarding() {
    use MouseTracking::{AnyMotion, ButtonMotion, Off, Press, PressRelease};
    use PressRoute::{Forward, Select};
    use WheelRoute::{ArrowKeys, Forward as WheelForward, Report};
    let settings = MouseSettings::default();
    let mut request = create_pane_request(ButtonMotion, MouseEncoding::Sgr);
    request.is_alternate_screen = true;
    assert_selection_overrides();
    for (tracking, alternate, press, wheel) in [
        (Off, false, Select, Report),
        (Off, true, Select, ArrowKeys),
        (Press, true, Forward, WheelForward),
        (PressRelease, false, Forward, WheelForward),
        (ButtonMotion, false, Forward, WheelForward),
        (AnyMotion, true, Forward, WheelForward),
    ] {
        request.tracking = tracking;
        request.is_alternate_screen = alternate;
        assert_eq!(
            press_route(&request, KeyModifiers::CONTROL, false, &settings),
            press
        );
        assert_eq!(
            wheel_route(&request, KeyModifiers::CONTROL, false, &settings),
            wheel
        );
    }
}

fn assert_selection_overrides() {
    let settings = MouseSettings::default();
    let mut request = create_pane_request(MouseTracking::ButtonMotion, MouseEncoding::Sgr);
    request.is_alternate_screen = true;
    for (modifiers, select_mode) in [
        (KeyModifiers::NONE, true),
        (KeyModifiers::SHIFT, false),
        (KeyModifiers::ALT, false),
    ] {
        assert_eq!(
            press_route(&request, modifiers, select_mode, &settings),
            PressRoute::Select
        );
        assert_eq!(
            wheel_route(&request, modifiers, select_mode, &settings),
            WheelRoute::Report
        );
        request.tracking = MouseTracking::Off;
        assert_eq!(
            wheel_route(&request, modifiers, select_mode, &settings),
            WheelRoute::Report
        );
        request.tracking = MouseTracking::ButtonMotion;
    }
}

#[test]
fn routing_respects_disabled_features() {
    let mut settings = MouseSettings::default();
    let mut request = create_pane_request(MouseTracking::ButtonMotion, MouseEncoding::Sgr);
    request.is_alternate_screen = true;
    settings.is_passthrough_enabled = false;
    assert_eq!(
        press_route(&request, KeyModifiers::NONE, false, &settings),
        PressRoute::Select
    );
    assert_eq!(
        wheel_route(&request, KeyModifiers::NONE, false, &settings),
        WheelRoute::Report
    );
    request.tracking = MouseTracking::Off;
    assert_eq!(
        wheel_route(&request, KeyModifiers::NONE, false, &settings),
        WheelRoute::Report
    );
    settings.is_passthrough_enabled = true;
    settings.is_wheel_to_arrows_enabled = false;
    assert_eq!(
        wheel_route(&request, KeyModifiers::NONE, false, &settings),
        WheelRoute::Report
    );
    request.tracking = MouseTracking::PressRelease;
    assert_eq!(
        wheel_route(&request, KeyModifiers::NONE, false, &settings),
        WheelRoute::Forward
    );
}

#[test]
fn routing_respects_custom_selection_modifiers() {
    let mut settings = MouseSettings::default();
    let request = create_pane_request(MouseTracking::PressRelease, MouseEncoding::Sgr);
    settings.selection_modifiers = KeyModifiers::CONTROL;
    for (modifiers, press, wheel) in [
        (
            KeyModifiers::CONTROL,
            PressRoute::Select,
            WheelRoute::Report,
        ),
        (KeyModifiers::ALT, PressRoute::Forward, WheelRoute::Forward),
    ] {
        assert_eq!(press_route(&request, modifiers, false, &settings), press);
        assert_eq!(wheel_route(&request, modifiers, false, &settings), wheel);
    }
    settings.selection_modifiers = KeyModifiers::NONE;
    assert_eq!(
        press_route(&request, KeyModifiers::NONE, false, &settings),
        PressRoute::Forward
    );
}
