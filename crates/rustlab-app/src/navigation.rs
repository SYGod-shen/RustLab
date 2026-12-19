//! Resolve one navigation intent *after* rendering the current view, so a
//! header, lesson, editor and console always belong to the same screen.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Intent {
    Go(Page),
    Open(usize),
    Load(usize, Mode),
    Demonstrate(usize),
    Search,
    Stage(usize),
    Review(u8),
    Restore(Option<i64>),
    Back,
    Forward,
}

#[derive(Clone)]
struct Location {
    page: Page,
    lesson: usize,
    mode: Mode,
    guide: u8,
    stage: usize,
    search: String,
    selection: Option<usize>,
    filter: u8,
    topic: usize,
    step: usize,
}

#[derive(Default)]
pub(super) struct Navigation {
    pub(super) pending: Option<Intent>,
    back: Vec<Location>,
    forward: Vec<Location>,
    pub(super) focus_search: bool,
    pub(super) search_composing: bool,
    pub(super) reset_list: bool,
    pub(super) reset_lab_scroll: bool,
    pub(super) selected_result: Option<usize>,
    pub(super) reveal_result: bool,
}

impl Navigation {
    pub(super) fn send(&mut self, intent: Intent) {
        self.pending = Some(intent);
    }
    pub(super) fn go(&mut self, page: Page) {
        self.send(Intent::Go(page));
    }
    pub(super) fn previous(&self) -> Option<Page> {
        self.back.last().map(|location| location.page)
    }
    pub(super) fn next(&self) -> Option<Page> {
        self.forward.last().map(|location| location.page)
    }
    pub(super) fn reset_results(&mut self) {
        self.reset_list = true;
        self.selected_result = None;
        self.reveal_result = false;
    }

    fn push(stack: &mut Vec<Location>, location: Location) {
        if stack.len() >= 48 {
            stack.remove(0);
        }
        stack.push(location);
    }
}

impl App {
    fn location(&self) -> Location {
        Location {
            page: self.page,
            lesson: self.active_index(),
            mode: self.mode,
            guide: self.guide,
            stage: self.stage,
            search: self.search.clone(),
            selection: self.nav.selected_result,
            filter: self.filter,
            topic: self.topic,
            step: self.step,
        }
    }

    fn revisit(&mut self, location: &Location) {
        if matches!(location.page, Page::Learn | Page::Project)
            && (self.active_index() != location.lesson || self.mode != location.mode)
        {
            self.attempt(|s| {
                s.load_lesson(location.lesson, location.mode)?;
                if location.page == Page::Project {
                    s.show_files()?;
                }
                Ok(())
            });
        } else {
            self.navigate(location.page);
        }
        if self.page != location.page {
            return;
        }
        match location.page {
            Page::Course => {
                self.nav.selected_result = location.selection;
                self.stage = location.stage;
                self.search.clone_from(&location.search);
                self.nav.focus_search = !self.search.is_empty();
            }
            Page::Review => self.filter = location.filter,
            Page::Learn => self.guide = location.guide,
            Page::Lab => {
                self.topic = location.topic;
                self.step = location.step;
            }
            _ => {}
        }
    }

    pub(super) fn shortcuts(&mut self, ctx: &Context) {
        // The closing dialog still absorbs pointer and editor events. Global
        // navigation can interrupt that fade immediately, even on a fast display.
        if self.dialog.is_some() || ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        let focus = ctx.memory(|m| m.focused());
        let can_slash =
            matches!(self.page, Page::Home | Page::Course) && focus != Some(Id::new("search"));
        let input = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::P) {
                self.open_commands();
                return None;
            }
            if i.consume_key(Modifiers::NONE, Key::F1) {
                self.dialog = Some(Dialog::Shortcuts);
                return None;
            }
            if i.consume_key(Modifiers::ALT, Key::ArrowLeft)
                || i.pointer.button_clicked(PointerButton::Extra1)
            {
                return Some(Intent::Back);
            }
            if i.consume_key(Modifiers::ALT, Key::ArrowRight)
                || i.pointer.button_clicked(PointerButton::Extra2)
            {
                return Some(Intent::Forward);
            }
            if i.consume_key(Modifiers::CTRL, Key::K)
                || (self.page == Page::Course && i.consume_key(Modifiers::CTRL, Key::F))
            {
                return Some(Intent::Search);
            }
            if can_slash && i.consume_key(Modifiers::NONE, Key::Slash) {
                i.events
                    .retain(|e| !matches!(e, Event::Text(t) if t == "/"));
                return Some(Intent::Search);
            }
            None
        });
        if let Some(intent) = input {
            overlays::cancel_closing_dialog(ctx);
            self.nav.send(intent);
        }
        self.zoom_shortcuts(ctx);
    }

    pub(super) fn finish_navigation(
        &mut self,
        ctx: &Context,
        span: motion::PaintSpan,
        clean_end: usize,
    ) {
        let Some(intent) = self.nav.pending.take() else {
            return;
        };
        let before = self.location();
        let mut direction = Vec2::Y;
        match intent {
            Intent::Go(page) => {
                if page == self.page {
                    return;
                }
                self.navigate(page);
            }
            Intent::Demonstrate(topic) => {
                self.navigate(Page::Lab);
                if self.page == Page::Lab {
                    self.topic = topic;
                    self.step = 0;
                    self.nav.reset_lab_scroll = true;
                }
            }
            Intent::Back | Intent::Forward => {
                let back = intent == Intent::Back;
                let target = if back {
                    self.nav.back.last()
                } else {
                    self.nav.forward.last()
                };
                let Some(target) = target.cloned() else {
                    return;
                };
                self.revisit(&target);
                direction = if back { -Vec2::X } else { Vec2::X };
            }
            Intent::Search => {
                if self.page != Page::Course {
                    self.navigate(Page::Course);
                }
                if self.page == Page::Course {
                    self.nav.focus_search = true;
                    ctx.request_repaint();
                }
            }
            Intent::Stage(stage) => {
                self.navigate(Page::Course);
                if self.page == Page::Course {
                    self.stage = stage;
                    self.search.clear();
                    self.nav.reset_results();
                }
            }
            Intent::Review(filter) => {
                self.navigate(Page::Review);
                if self.page == Page::Review {
                    self.filter = filter;
                    self.nav.reset_results();
                }
            }
            Intent::Restore(snapshot) => self.attempt(|s| s.replace(snapshot)),
            Intent::Open(index) => {
                self.open(index);
                direction = Vec2::X;
            }
            Intent::Load(index, mode) => {
                self.attempt(|s| s.load_lesson(index, mode));
                direction = Vec2::X;
            }
        }
        // Mode and lesson changes use the workspace's own content transitions.
        // Keep the header, tabs and panels completely still.
        if before.page == self.page {
            if self.active_index() != before.lesson || self.mode != before.mode {
                self.nav.forward.clear();
                ctx.request_repaint();
            }
            return;
        }
        if direction == Vec2::Y && (self.page as u8) < (before.page as u8) {
            direction = -Vec2::Y;
        }
        match intent {
            Intent::Back => {
                self.nav.back.pop();
                Navigation::push(&mut self.nav.forward, before);
            }
            Intent::Forward => {
                self.nav.forward.pop();
                Navigation::push(&mut self.nav.back, before);
            }
            _ => {
                Navigation::push(&mut self.nav.back, before);
                self.nav.forward.clear();
            }
        }
        self.zoom_preview = None;
        self.playback = Default::default();
        if self.page != Page::Course {
            self.nav.focus_search = false;
            self.nav.search_composing = false;
        }
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.motion
            .leave(ctx, span, self.page, direction, clean_end);
    }
}
