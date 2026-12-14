//! First-run setup as one guided path: a fixed order, one step at a time,
//! one button per step. Pure, so every state is testable; `Studio` gathers
//! the facts and performs the actions.
//!
//! Order: run ACA from Applications, enable ACA's background service, Input
//! Monitoring for ACA and ACA Reader together, then Accessibility. A step
//! that is already satisfied is never shown, so nothing is asked twice.
use crate::{permissions::Access, service::Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Step {
    /// macOS runs a downloaded app from a temporary read-only copy until it
    /// is moved; the background service would point at that copy.
    MoveToApplications,
    EnableService,
    InputMonitoring,
    Accessibility,
}

/// The one button a step offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    QuitToMove,
    EnableService,
    OpenLoginItems,
    OpenInputMonitoring,
    /// macOS applies ACA's own Input Monitoring only after ACA restarts.
    ReopenAca,
    RestartReader,
    OpenAccessibility,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::QuitToMove => "Quit ACA",
            Self::EnableService => "Enable ACA",
            Self::OpenLoginItems => "Open Login Items",
            Self::OpenInputMonitoring => "Open Input Monitoring",
            Self::ReopenAca => "Reopen ACA",
            Self::RestartReader => "Restart ACA Reader",
            Self::OpenAccessibility => "Open Accessibility",
        }
    }
}

/// What ACA knows right now. `asked_*` are explicit clicks in this run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The build has a background reader (managed-reader).
    pub managed: bool,
    pub translocated: bool,
    /// `None` until the first status answer arrives.
    pub service: Option<Status>,
    /// Registration or removal is in progress.
    pub service_busy: bool,
    pub service_error: Option<String>,
    pub input: Access,
    pub accessibility: bool,
    /// The reader answered over its authenticated connection.
    pub reader_up: bool,
    /// The service is enabled but the reader has not answered for a while.
    pub reader_silent: bool,
    pub reader_input: Access,
    pub asked_input: bool,
}

/// One app's line inside a step, e.g. "ACA Reader · Allowed".
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Item {
    pub name: &'static str,
    /// `None` while it cannot be known yet (the reader is starting).
    pub allowed: Option<bool>,
    pub note: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Guide {
    pub step: Step,
    /// 1-based position among the steps this build has.
    pub number: usize,
    pub total: usize,
    pub title: &'static str,
    /// What the permission or step is for, in one sentence.
    pub purpose: &'static str,
    /// What to do or what ACA is waiting for now.
    pub status: String,
    pub items: Vec<Item>,
    pub action: Option<Action>,
    /// ACA is waiting on macOS or the reader; show progress.
    pub busy: bool,
}

fn steps(f: &Facts) -> Vec<Step> {
    let mut steps = vec![];
    if f.translocated {
        steps.push(Step::MoveToApplications);
    }
    if f.managed {
        steps.push(Step::EnableService);
    }
    steps.extend([Step::InputMonitoring, Step::Accessibility]);
    steps
}

fn done(step: Step, f: &Facts) -> bool {
    match step {
        Step::MoveToApplications => !f.translocated,
        Step::EnableService => f.service == Some(Status::Enabled),
        Step::InputMonitoring => f.input.allowed() && (!f.managed || f.reader_input.allowed()),
        Step::Accessibility => f.accessibility,
    }
}

/// The first unfinished step, or `None` when ACA is set up.
pub fn current(f: &Facts) -> Option<Step> {
    steps(f).into_iter().find(|&s| !done(s, f))
}

pub fn guide(f: &Facts) -> Option<Guide> {
    let step = current(f)?;
    let all = steps(f);
    let number = all.iter().position(|&s| s == step).unwrap() + 1;
    let base = |title, purpose, status: String, action, busy| Guide {
        step,
        number,
        total: all.len(),
        title,
        purpose,
        status,
        items: vec![],
        action,
        busy,
    };
    Some(match step {
        Step::MoveToApplications => base(
            "Move ACA to Applications",
            "macOS is running ACA from a temporary copy, so its background service and permissions would not stick.",
            "Quit ACA, drag ACA.app into the Applications folder, then open it from there. Setup continues where it left off.".into(),
            Some(Action::QuitToMove),
            false,
        ),
        Step::EnableService => {
            let purpose = "Starts ACA Reader, the part of ACA that reads the remote's buttons in the background.";
            match f.service {
                _ if f.service_busy => base(
                    "Enable ACA",
                    purpose,
                    "Enabling ACA…".into(),
                    None,
                    true,
                ),
                None => base(
                    "Enable ACA",
                    purpose,
                    "Checking the background service…".into(),
                    None,
                    true,
                ),
                Some(Status::RequiresApproval) => base(
                    "Enable ACA",
                    purpose,
                    "macOS needs your approval: switch on ACA in Login Items & Extensions. This step finishes by itself.".into(),
                    Some(Action::OpenLoginItems),
                    false,
                ),
                Some(_) => base(
                    "Enable ACA",
                    purpose,
                    match &f.service_error {
                        Some(error) => format!("{error} Try again."),
                        None => "macOS may ask you to approve it once.".into(),
                    },
                    Some(Action::EnableService),
                    false,
                ),
            }
        }
        Step::InputMonitoring => input_monitoring(f, base),
        Step::Accessibility => base(
            "Accessibility",
            "Lets ACA run your button actions, move the pointer and type with its keyboard.",
            "Switch on ACA in Accessibility (called Device Control and Data Access on newer macOS). This step finishes by itself.".into(),
            Some(Action::OpenAccessibility),
            false,
        ),
    })
}

fn input_monitoring(
    f: &Facts,
    base: impl Fn(&'static str, &'static str, String, Option<Action>, bool) -> Guide,
) -> Guide {
    let title = "Input Monitoring";
    let aca = f.input.allowed();
    let reader = f.reader_input.allowed();
    let purpose = if f.managed {
        "Lets ACA and ACA Reader see every button on the remote. They are two entries in the same list and both need it."
    } else {
        "Lets ACA see every button on the remote."
    };
    let mut items = vec![Item {
        name: "ACA",
        allowed: Some(aca),
        note: if aca {
            "Allowed"
        } else if f.asked_input {
            "Switch on, then reopen ACA"
        } else {
            "Not allowed yet"
        },
    }];
    if f.managed {
        items.push(Item {
            name: "ACA Reader",
            allowed: f.reader_up.then_some(reader),
            note: if !f.reader_up && f.reader_silent {
                "Not answering"
            } else if !f.reader_up {
                "Starting…"
            } else if reader {
                "Allowed"
            } else if f.asked_input {
                "Waiting for the switch…"
            } else {
                "Not allowed yet"
            },
        });
    }
    let (status, action, busy) = if !aca && !f.asked_input {
        (
            if f.managed {
                "Switch on ACA and ACA Reader in the list, or drag both in from the small ACA window."
            } else {
                "Switch on ACA in the list, or drag it in from the small ACA window."
            }
            .to_string(),
            Some(Action::OpenInputMonitoring),
            false,
        )
    } else if !aca {
        (
            "After you switch on ACA, macOS asks to quit and reopen it. Choose Quit & Reopen, or Reopen ACA here; ACA comes back to this step.".into(),
            Some(Action::ReopenAca),
            false,
        )
    } else if f.managed && !f.reader_up && f.reader_silent {
        (
            "ACA Reader is not answering. Restart it; this keeps your settings.".into(),
            Some(Action::RestartReader),
            false,
        )
    } else if f.managed && !f.reader_up {
        ("Starting ACA Reader…".into(), None, true)
    } else if f.asked_input {
        (
            "Switch on ACA Reader. ACA notices within a few seconds.".into(),
            Some(Action::OpenInputMonitoring),
            true,
        )
    } else {
        (
            "Switch on ACA Reader in the list, or drag it in from the small ACA window.".into(),
            Some(Action::OpenInputMonitoring),
            false,
        )
    };
    let mut guide = base(title, purpose, status, action, busy);
    guide.items = items;
    guide
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Facts {
        Facts {
            managed: true,
            service: Some(Status::NotRegistered),
            ..Default::default()
        }
    }
    fn walk(f: &Facts) -> (Step, Option<Action>) {
        let g = guide(f).unwrap();
        (g.step, g.action)
    }

    #[test]
    fn steps_run_in_a_fixed_order_and_finish() {
        let mut f = fresh();
        assert_eq!(walk(&f), (Step::EnableService, Some(Action::EnableService)));
        f.service = Some(Status::RequiresApproval);
        assert_eq!(
            walk(&f),
            (Step::EnableService, Some(Action::OpenLoginItems))
        );
        f.service = Some(Status::Enabled);
        assert_eq!(
            walk(&f),
            (Step::InputMonitoring, Some(Action::OpenInputMonitoring))
        );
        f.input = Access::Granted;
        f.reader_up = true;
        f.reader_input = Access::Granted;
        assert_eq!(
            walk(&f),
            (Step::Accessibility, Some(Action::OpenAccessibility))
        );
        f.accessibility = true;
        assert_eq!(guide(&f), None);
    }

    #[test]
    fn granted_steps_are_never_shown_again() {
        // Accessibility granted first still waits its turn, and is skipped then.
        let mut f = fresh();
        f.accessibility = true;
        f.service = Some(Status::Enabled);
        f.input = Access::Granted;
        f.reader_up = true;
        f.reader_input = Access::Granted;
        assert_eq!(current(&f), None);
        f.service = Some(Status::NotRegistered);
        assert_eq!(current(&f), Some(Step::EnableService));
    }

    #[test]
    fn input_monitoring_asks_for_both_apps_once() {
        let mut f = fresh();
        f.service = Some(Status::Enabled);
        f.reader_up = true;
        let g = guide(&f).unwrap();
        assert_eq!(g.items.len(), 2);
        assert_eq!(g.action, Some(Action::OpenInputMonitoring));
        // After the click, ACA's own switch needs a restart, never a second request.
        f.asked_input = true;
        assert_eq!(guide(&f).unwrap().action, Some(Action::ReopenAca));
        // After reopening ACA is allowed; the reader's switch is awaited.
        f.input = Access::Granted;
        let g = guide(&f).unwrap();
        assert_eq!(g.action, Some(Action::OpenInputMonitoring));
        assert!(g.busy);
        // A restarting reader reads Unknown for a moment; still the same step.
        f.reader_input = Access::Unknown;
        assert_eq!(guide(&f).unwrap().step, Step::InputMonitoring);
        f.reader_input = Access::Granted;
        assert_eq!(current(&f), Some(Step::Accessibility));
    }

    #[test]
    fn a_silent_reader_offers_a_restart_instead_of_spinning() {
        let mut f = fresh();
        f.service = Some(Status::Enabled);
        f.input = Access::Granted;
        assert_eq!(guide(&f).unwrap().action, None);
        assert!(guide(&f).unwrap().busy);
        f.reader_silent = true;
        assert_eq!(guide(&f).unwrap().action, Some(Action::RestartReader));
    }

    #[test]
    fn a_temporary_copy_must_move_first() {
        let mut f = fresh();
        f.translocated = true;
        let g = guide(&f).unwrap();
        assert_eq!(
            (g.step, g.number, g.total),
            (Step::MoveToApplications, 1, 4)
        );
    }

    #[test]
    fn single_app_builds_skip_the_service_and_reader() {
        let f = Facts {
            managed: false,
            ..Default::default()
        };
        let g = guide(&f).unwrap();
        assert_eq!((g.step, g.number, g.total), (Step::InputMonitoring, 1, 2));
        assert_eq!(g.items.len(), 1);
    }
}
