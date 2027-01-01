use super::*;
use crate::PaneExit;

const GRACE: Duration = Duration::from_secs(5);
const ALMOST_GRACE: Duration = Duration::from_millis(4_999);
const MOMENT: Duration = Duration::from_millis(1);

fn exited(code: u32) -> PaneStatus {
    PaneStatus::Exited(PaneExit {
        code: Some(code),
        signal: None,
    })
}

struct Watched {
    supervisor: PaneSupervisor<&'static str>,
    started_at: Instant,
}

impl Watched {
    fn start(resumed: Option<&'static str>, should_relaunch: bool) -> Self {
        let started_at = Instant::now();
        let mut supervisor = PaneSupervisor::new(SupervisorSettings {
            should_relaunch,
            ..SupervisorSettings::default()
        });
        supervisor.note_spawned(resumed, started_at);
        Self {
            supervisor,
            started_at,
        }
    }

    fn observe(
        &mut self,
        status: &PaneStatus,
        is_refusal_proven: bool,
        after: Duration,
    ) -> Option<PaneEnding<&'static str>> {
        self.supervisor
            .observe(Some(status), is_refusal_proven, self.started_at + after)
    }
}

#[test]
fn a_child_seen_running_for_the_whole_grace_is_started() {
    let mut watched = Watched::start(None, false);
    assert_eq!(
        watched.supervisor.next_deadline(),
        Some(watched.started_at + GRACE)
    );

    assert_eq!(
        watched.observe(&PaneStatus::Running, false, ALMOST_GRACE),
        None
    );
    assert!(watched.supervisor.next_deadline().is_some());
    assert_eq!(watched.observe(&PaneStatus::Running, false, GRACE), None);

    assert_eq!(watched.supervisor.next_deadline(), None);
    assert_eq!(
        watched.observe(&exited(1), false, GRACE),
        Some(PaneEnding::Close)
    );
}

#[test]
fn a_started_child_that_ends_is_started_again_only_when_asked_for() {
    for (should_relaunch, ending) in [(true, PaneEnding::Relaunch), (false, PaneEnding::Close)] {
        for code in [0, 1] {
            let mut watched = Watched::start(Some("a"), should_relaunch);
            watched.observe(&PaneStatus::Running, false, GRACE);

            assert_eq!(
                watched.observe(&exited(code), true, GRACE),
                Some(ending.clone()),
                "exit code {code}"
            );
        }
    }
}

#[test]
fn a_quick_success_closes_the_pane_even_when_restarts_are_on() {
    let mut watched = Watched::start(Some("a"), true);

    assert_eq!(
        watched.observe(&exited(0), true, MOMENT),
        Some(PaneEnding::Close)
    );
}

#[test]
fn a_proven_refusal_starts_a_new_conversation_and_is_remembered() {
    let mut watched = Watched::start(Some("a"), true);

    let ending = watched.observe(&exited(1), true, MOMENT);

    assert_eq!(ending, Some(PaneEnding::RelaunchFresh { refused: "a" }));
    assert!(watched.supervisor.was_refused(&"a"));
    assert!(!watched.supervisor.was_refused(&"b"));
}

#[test]
fn the_new_conversation_after_a_refusal_is_watched_from_its_own_start() {
    let mut watched = Watched::start(Some("a"), true);
    assert_eq!(
        watched.observe(&exited(1), true, MOMENT),
        Some(PaneEnding::RelaunchFresh { refused: "a" })
    );

    let restarted_at = watched.started_at + GRACE;
    watched.supervisor.note_spawned(None, restarted_at);

    assert_eq!(
        watched.supervisor.next_deadline(),
        Some(restarted_at + GRACE)
    );
    assert!(watched.supervisor.was_refused(&"a"));
    assert_eq!(
        watched.observe(&exited(1), true, GRACE + MOMENT),
        Some(PaneEnding::StartupFailed)
    );
}

#[test]
fn every_other_early_failure_is_a_failed_start() {
    let mut without_proof = Watched::start(Some("a"), true);
    assert_eq!(
        without_proof.observe(&exited(1), false, MOMENT),
        Some(PaneEnding::StartupFailed)
    );
    assert!(!without_proof.supervisor.was_refused(&"a"));

    let mut not_resuming = Watched::start(None, true);
    assert_eq!(
        not_resuming.observe(&exited(1), true, MOMENT),
        Some(PaneEnding::StartupFailed)
    );

    let mut submitted_to = Watched::start(Some("a"), true);
    submitted_to.supervisor.note_submitted();
    assert_eq!(
        submitted_to.observe(&exited(1), true, MOMENT),
        Some(PaneEnding::StartupFailed)
    );
}

#[test]
fn a_lost_child_is_reported_and_never_started_again() {
    for running_for in [MOMENT, GRACE] {
        let mut watched = Watched::start(Some("a"), true);
        watched.observe(&PaneStatus::Running, false, running_for);

        assert_eq!(
            watched.observe(&PaneStatus::Lost, true, running_for),
            Some(PaneEnding::Lost)
        );
        assert_eq!(watched.observe(&PaneStatus::Lost, true, running_for), None);
    }
}

#[test]
fn an_unknown_status_keeps_the_pane_open_and_changes_nothing() {
    let mut watched = Watched::start(None, true);

    assert_eq!(watched.observe(&PaneStatus::Unknown, true, GRACE), None);
    assert_eq!(
        watched.supervisor.observe(None, true, watched.started_at),
        None
    );

    assert_eq!(
        watched.observe(&exited(1), true, GRACE),
        Some(PaneEnding::StartupFailed)
    );
}

#[test]
fn each_end_is_reported_once_and_a_child_the_app_stopped_never() {
    let mut watched = Watched::start(None, false);
    assert!(watched.observe(&exited(1), false, MOMENT).is_some());
    assert_eq!(watched.observe(&exited(1), false, MOMENT), None);

    let mut stopped = Watched::start(None, true);
    stopped.supervisor.note_stopped();
    assert_eq!(stopped.observe(&exited(1), false, MOMENT), None);
    assert_eq!(stopped.supervisor.next_deadline(), None);
}

#[test]
fn a_refusal_from_another_pane_can_be_remembered() {
    let mut supervisor = PaneSupervisor::new(SupervisorSettings::default());

    supervisor.refuse("a");

    assert!(supervisor.was_refused(&"a"));
}

#[test]
fn a_grace_too_long_to_reach_has_no_deadline_and_never_counts_as_started() {
    let mut supervisor = PaneSupervisor::<()>::new(SupervisorSettings {
        startup_grace: Duration::MAX,
        should_relaunch: true,
    });
    let started_at = Instant::now();

    supervisor.note_spawned(None, started_at);

    assert_eq!(supervisor.next_deadline(), None);
    supervisor.observe(Some(&PaneStatus::Running), false, started_at + GRACE);
    assert_eq!(
        supervisor.observe(Some(&exited(1)), false, started_at + GRACE),
        Some(PaneEnding::StartupFailed)
    );
}
