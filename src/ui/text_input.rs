use crate::ui::theme::Palette;
use gpui::{
    ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, SharedString, Window, div, prelude::*, px,
};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum TextInputEvent {
    Changed(String),
    Submitted(String),
}

pub struct TextInput {
    pub value: String,
    pub placeholder: SharedString,
    pub disabled: bool,
    pub dark: bool,
    cursor: usize, // byte offset aligned to char boundary
    focus_handle: FocusHandle,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        cx: &mut Context<Self>,
        initial: impl Into<String>,
        placeholder: impl Into<SharedString>,
        dark: bool,
    ) -> Self {
        let val = initial.into();
        let cursor = val.len();
        Self {
            value: val,
            placeholder: placeholder.into(),
            disabled: false,
            dark,
            cursor,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn set_value(&mut self, val: impl Into<String>, cx: &mut Context<Self>) {
        self.value = val.into();
        self.cursor = self.value.len();
        cx.notify();
    }

    pub fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        self.dark = dark;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    fn prev_char_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let mut i = idx - 1;
        while i > 0 && !self.value.is_char_boundary(i) {
            i -= 1;
        }
        i
    }

    fn next_char_boundary(&self, idx: usize) -> usize {
        if idx >= self.value.len() {
            return self.value.len();
        }
        let mut i = idx + 1;
        while i < self.value.len() && !self.value.is_char_boundary(i) {
            i += 1;
        }
        i
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let ks = &ev.keystroke;
        let cmd = ks.modifiers.platform || ks.modifiers.control;

        if cmd {
            match ks.key.as_str() {
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(txt) = item.text() {
                            let clean: String =
                                txt.chars().filter(|&c| c != '\n' && c != '\r').collect();
                            self.value.insert_str(self.cursor, &clean);
                            self.cursor += clean.len();
                            cx.emit(TextInputEvent::Changed(self.value.clone()));
                            cx.notify();
                        }
                    }
                    return;
                }
                "c" => {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    return;
                }
                "a" => {
                    self.cursor = self.value.len();
                    cx.notify();
                    return;
                }
                "backspace" => {
                    self.value.clear();
                    self.cursor = 0;
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                    return;
                }
                _ => return,
            }
        }

        match ks.key.as_str() {
            "backspace" => {
                if self.cursor > 0 {
                    let prev = self.prev_char_boundary(self.cursor);
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
            }
            "delete" => {
                if self.cursor < self.value.len() {
                    let next = self.next_char_boundary(self.cursor);
                    self.value.replace_range(self.cursor..next, "");
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
            }
            "left" => {
                self.cursor = self.prev_char_boundary(self.cursor);
                cx.notify();
            }
            "right" => {
                self.cursor = self.next_char_boundary(self.cursor);
                cx.notify();
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                self.cursor = self.value.len();
                cx.notify();
            }
            "enter" => {
                cx.emit(TextInputEvent::Submitted(self.value.clone()));
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    if !ch.chars().all(|c| c.is_control()) {
                        self.value.insert_str(self.cursor, ch);
                        self.cursor += ch.len();
                        cx.emit(TextInputEvent::Changed(self.value.clone()));
                        cx.notify();
                    }
                }
            }
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_mode(self.dark);
        let focused = self.focus_handle.is_focused(window);
        let border_col = if focused { p.primary } else { p.border_strong };
        let bg_col = if self.disabled {
            p.surface_2
        } else {
            p.surface
        };

        let display = if self.value.is_empty() && !focused {
            div()
                .text_color(p.text_muted)
                .child(self.placeholder.clone())
        } else if focused && !self.disabled {
            let (left, right) = self.value.split_at(self.cursor.min(self.value.len()));
            div()
                .flex()
                .items_center()
                .text_color(p.text)
                .child(left.to_string())
                .child(div().w(px(1.5)).h(px(15.0)).bg(p.primary))
                .child(right.to_string())
        } else {
            div().text_color(p.text).child(self.value.clone())
        };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseDownEvent, window, cx| {
                    if !this.disabled {
                        this.cursor = this.value.len();
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    }
                }),
            )
            .h(px(32.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(6.0))
            .border_1()
            .border_color(border_col)
            .bg(bg_col)
            .text_sm()
            .child(display)
    }
}
