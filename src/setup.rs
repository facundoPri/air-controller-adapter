//! First-run setup as one guided path: a fixed order, one step at a time,
//! one button per step. Pure, so every state is testable; `Studio` gathers
//! the facts and performs the actions.
//!
//! Order: run ACA from Applications, enable ACA's background reader (removing
//! the separate reader of earlier versions first), Input Monitoring, then
//! Accessibility. ACA and its background reader are one app with one
//! Input Monitoring switch. A step that is already satisfied is never shown,
//! so nothing is asked twice.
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
    /// Remove the separate ACA Reader service left by preview.4 to preview.7.
    RemoveOldReader,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::QuitToMove => "Quit ACA",
            Self::EnableService => "Enable ACA",
            Self::OpenLoginItems => "Open Login Items",
            Self::OpenInputMonitoring => "Open Input Monitoring",
            Self::ReopenAca => "Reopen ACA",
            Self::RestartReader => "Restart background reader",
            Self::OpenAccessibility => "Open Accessibility",
            Self::RemoveOldReader => "Remove old reader",
        }
    }
}

/// The separate ACA Reader service of preview.4 to preview.7.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Legacy {
    /// Not registered (or never was).
    #[default]
    Gone,
    /// Found registered; removal is running.
    Removing,
    /// Removal failed with this message; setup offers to try again.
    Failed(String),
    /// Removal failed repeatedly. Setup no longer waits on it; Connection
    /// reports it.
    Stuck(String),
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
    pub legacy: Legacy,
    /// This Mac ran the two-app version (preview.4 to preview.7) before.
    pub upgraded: bool,
}

/// One line inside a step, e.g. "Background reader · Allowed".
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
        Step::EnableService => {
            f.service == Some(Status::Enabled)
                && matches!(f.legacy, Legacy::Gone | Legacy::Stuck(_))
        }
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
            let purpose = if f.upgraded {
                "ACA now reads the remote's buttons in the background by itself, without a separate ACA Reader, so it is enabled once more."
            } else {
                "Starts ACA's background reader, which reads the remote's buttons while you use other apps."
            };
            match f.service {
                _ if f.legacy == Legacy::Removing => base(
                    "Enable ACA",
                    purpose,
                    "Removing the previous ACA Reader service…".into(),
                    None,
                    true,
                ),
                _ if matches!(f.legacy, Legacy::Failed(_)) => base(
                    "Enable ACA",
                    purpose,
                    match &f.legacy {
                        Legacy::Failed(error) => format!(
                            "The previous ACA Reader service could not be removed: {error} Try again; your settings are kept."
                        ),
                        _ => unreachable!(),
                    },
                    Some(Action::RemoveOldReader),
                    false,
                ),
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
        "Lets ACA see every button on the remote, also in the background. One switch covers ACA and its background reader."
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
            name: "Background reader",
            allowed: f.reader_up.then_some(reader),
            note: if !f.reader_up && f.reader_silent {
                "Not answering"
            } else if !f.reader_up {
                "Starting…"
            } else if reader {
                "Allowed"
            } else if aca {
                "Picking up the switch…"
            } else {
                "Uses the same switch"
            },
        });
    }
    let (status, action, busy) = if !aca && !f.asked_input {
        (
            if f.upgraded {
                "Switch on ACA in the list, or drag it in from the small ACA window. The old ACA Reader entry is no longer used."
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
            "The background reader is not answering. Restart it; this keeps your settings.".into(),
            Some(Action::RestartReader),
            false,
        )
    } else if f.managed && !f.reader_up {
        ("Starting the background reader…".into(), None, true)
    } else {
        // ACA's own process keeps its first answer until it restarts, while
        // the reader restarts by itself and sees the switch as it is now. So
        // a reader that still says no usually catches up within seconds, and
        // otherwise means the switch was turned off again.
        (
            "The background reader is picking up ACA's switch. If ACA is off in Input Monitoring, switch it on; this updates by itself.".into(),
            Some(Action::OpenInputMonitoring),
            true,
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
    fn input_monitoring_is_one_switch_asked_once() {
        let mut f = fresh();
        f.service = Some(Status::Enabled);
        f.reader_up = true;
        let g = guide(&f).unwrap();
        // ACA's switch plus the reader's view of that same switch.
        assert_eq!(
            g.items.iter().map(|i| i.name).collect::<Vec<_>>(),
            ["ACA", "Background reader"]
        );
        assert_eq!(g.action, Some(Action::OpenInputMonitoring));
        // After the click, ACA's own switch needs a restart, never a second request.
        f.asked_input = true;
        assert_eq!(guide(&f).unwrap().action, Some(Action::ReopenAca));
        // After reopening, the reader picks up the same switch by itself:
        // nothing else is asked for.
        f.input = Access::Granted;
        let g = guide(&f).unwrap();
        assert!(g.busy);
        assert_eq!(g.items.len(), 2);
        assert!(g.status.contains("ACA's switch"));
        // A restarting reader reads Unknown for a moment; still the same step.
        f.reader_input = Access::Unknown;
        assert_eq!(guide(&f).unwrap().step, Step::InputMonitoring);
        f.reader_input = Access::Granted;
        assert_eq!(current(&f), Some(Step::Accessibility));
    }

    #[test]
    fn an_upgrade_removes_the_old_reader_before_anything_else() {
        let mut f = fresh();
        f.upgraded = true;
        // The new service is already approved, yet the old one must go first.
        f.service = Some(Status::Enabled);
        f.legacy = Legacy::Removing;
        let g = guide(&f).unwrap();
        assert_eq!(
            (g.step, g.action, g.busy),
            (Step::EnableService, None, true)
        );
        f.legacy = Legacy::Failed("Operation not permitted".into());
        let g = guide(&f).unwrap();
        assert_eq!(g.action, Some(Action::RemoveOldReader));
        assert!(g.status.contains("Operation not permitted"));
        f.legacy = Legacy::Gone;
        // After repeated failures setup moves on; Connection reports it.
        f.legacy = Legacy::Stuck("Operation not permitted".into());
        assert_ne!(current(&f), Some(Step::EnableService));
        f.legacy = Legacy::Gone;
        assert_eq!(current(&f), Some(Step::InputMonitoring));
    }

    #[test]
    fn an_upgrade_explains_the_new_approval_and_keeps_granted_permissions() {
        let mut f = fresh();
        f.upgraded = true;
        f.service = Some(Status::RequiresApproval);
        // Permissions ACA already had carry over: only the approval is asked.
        f.input = Access::Granted;
        f.accessibility = true;
        let g = guide(&f).unwrap();
        assert_eq!(g.action, Some(Action::OpenLoginItems));
        assert!(g.purpose.contains("enabled once more"));
        f.service = Some(Status::Enabled);
        f.reader_up = true;
        f.reader_input = Access::Granted;
        assert_eq!(guide(&f), None);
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
