//! Guided setup: one step at a time, in a fixed order, with one button.
//! The step comes from the core (`ready_for_air::setup`) and advances by
//! itself when macOS reports the change.

use super::{StudioApp, theme::*};
use gpui_kit::{
    component::{
        Icon, IconName, Sizable,
        button::{Button, ButtonVariants},
    },
    prelude::FluentBuilder,
    *,
};
use ready_for_air::{
    lifecycle::ConnectionCommand,
    setup::{Action, Guide},
};

impl StudioApp {
    fn run_setup(&mut self, action: Action, cx: &mut Context<Self>) {
        match action {
            Action::ReopenAca => match super::reopen_app() {
                Ok(()) => cx.quit(),
                Err(e) => self.report("setup", Err(e)),
            },
            Action::QuitToMove => cx.quit(),
            _ => {
                self.setup_reported = self.studio.setup_guide().map(|g| g.step);
                let result = self.studio.setup_action(action);
                self.report("setup", result);
            }
        }
        cx.notify();
    }

    /// The current setup step as one card. `compact` drops the page chrome
    /// for use inside Connection.
    pub(super) fn render_setup_step(
        &self,
        guide: &Guide,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let progress = div().flex().gap_1().children((1..=guide.total).map(|n| {
            div()
                .h(px(4.))
                .w(px(28.))
                .rounded_full()
                .bg(rgb(if n < guide.number {
                    ACCENT
                } else if n == guide.number {
                    TEXT
                } else {
                    BORDER_STRONG
                }))
        }));
        let items = guide.items.iter().map(|item| {
            let (color, mark) = match item.allowed {
                Some(true) => (ACCENT, Some(IconName::Check)),
                Some(false) => (WARN, None),
                None => (FAINT, None),
            };
            div()
                .flex()
                .items_center()
                .gap_3()
                .min_h(px(28.))
                .text_size(px(13.))
                .child(
                    div()
                        .w(px(16.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match mark {
                            Some(icon) => Icon::new(icon)
                                .xsmall()
                                .text_color(rgb(color))
                                .into_any_element(),
                            None if item.allowed.is_none() => spinner(FAINT).into_any_element(),
                            None => dot(color).into_any_element(),
                        }),
                )
                .child(div().w(px(110.)).text_color(rgb(TEXT)).child(item.name))
                .child(div().text_color(rgb(MUTED)).child(item.note))
        });
        let action = guide.action;
        card()
            .w(px(if compact { 640. } else { 560. }))
            .max_w_full()
            .flex_none()
            .gap_4()
            .p(px(if compact { 20. } else { 28. }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(eyebrow(format!(
                        "SETUP · STEP {} OF {}",
                        guide.number, guide.total
                    )))
                    .child(progress),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(if compact { 18. } else { 24. }))
                            .line_height(px(if compact { 24. } else { 30. }))
                            .font_weight(FontWeight::BOLD)
                            .child(guide.title),
                    )
                    .child(caption(guide.purpose)),
            )
            .when(!guide.items.is_empty(), |d| {
                d.child(div().flex().flex_col().gap_1().children(items))
            })
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .when(guide.busy, |d| d.child(spinner(WARN)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .text_size(px(13.5))
                            .line_height(px(20.))
                            .text_color(rgb(TEXT))
                            .child(guide.status.clone()),
                    ),
            )
            .when_some(action, |d, action| {
                d.child(
                    div().flex().child(
                        Button::new("setup-action")
                            .label(action.label())
                            .primary()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.run_setup(action, cx);
                            })),
                    ),
                )
            })
            // A message belongs to the step whose button produced it.
            .when_some(
                self.message("setup")
                    .filter(|_| self.setup_reported == Some(guide.step))
                    .cloned(),
                |d, m| d.child(notice(&m)),
            )
    }

    /// Setup finished in this run: say so, then move on to the remote.
    pub(super) fn render_setup_done(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        card()
            .w(px(560.))
            .max_w_full()
            .flex_none()
            .gap_4()
            .p(px(28.))
            .child(eyebrow("SETUP COMPLETE"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(Icon::new(IconName::CircleCheck).text_color(rgb(ACCENT)))
                    .child(
                        div()
                            .text_size(px(24.))
                            .line_height(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .child("Done"),
                    ),
            )
            .child(caption(
                "ACA is enabled and allowed. Next, connect your MR-01.",
            ))
            .child(
                div().flex().child(
                    Button::new("setup-done")
                        .label("Connect the remote")
                        .primary()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.studio.setup_just_finished = false;
                            this.run_command(ConnectionCommand::Connect);
                            cx.notify();
                        })),
                ),
            )
    }

    /// A centered page for the Buttons view while setup is open or just done.
    pub(super) fn render_setup_page(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.offline_editing {
            return None;
        }
        let body = if let Some(guide) = self.studio.setup_guide() {
            self.render_setup_step(&guide, false, cx).into_any_element()
        } else if self.studio.setup_just_finished {
            self.render_setup_done(cx).into_any_element()
        } else {
            return None;
        };
        Some(
            div()
                .id("setup-page")
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .child(div().flex_1().min_h(px(16.)))
                .child(body)
                .child(
                    div().pt_3().child(
                        Button::new("setup-offline")
                            .label("Edit mappings offline")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.offline_editing = true;
                                cx.notify();
                            })),
                    ),
                )
                .child(div().flex_1().min_h(px(16.)))
                .into_any_element(),
        )
    }
}
