//! Utilities for the terminal UI of toipe.
use std::{
    fmt::Display,
    io::{stdout, BufWriter, Stdout, Write},
};

use crossterm::{
    cursor::{Hide, MoveTo, SetCursorStyle, Show},
    execute, queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, size, Clear, ClearType},
};

use crate::ToipeError;
use anyhow::Result;

const MIN_LINE_WIDTH: usize = 50;

// Catppuccin Mocha palette
pub mod catppuccin {
    use crossterm::style::Color;
    pub const TEXT: Color = Color::Rgb {
        r: 205,
        g: 214,
        b: 244,
    }; // #cdd6f4
    pub const OVERLAY0: Color = Color::Rgb {
        r: 88,
        g: 91,
        b: 112,
    }; // #585b70 (upcoming)
    pub const GREEN: Color = Color::Rgb {
        r: 166,
        g: 227,
        b: 161,
    }; // #a6e3a1 (correct)
    pub const RED: Color = Color::Rgb {
        r: 243,
        g: 139,
        b: 168,
    }; // #f38ba8 (error)
    pub const BLUE: Color = Color::Rgb {
        r: 137,
        g: 180,
        b: 250,
    }; // #89b4fa
    pub const MAUVE: Color = Color::Rgb {
        r: 203,
        g: 166,
        b: 247,
    }; // #cba6f7
}

pub trait HasLength {
    fn length(&self) -> usize;
}

#[derive(Debug, Clone)]
pub struct Text {
    text: String,
    length: usize,
    color: Option<Color>,
    underline: bool,
}

impl Text {
    pub fn new(text: String) -> Self {
        let length = text.chars().count();
        Self {
            text,
            length,
            color: None,
            underline: false,
        }
    }
    pub fn raw_text(&self) -> &String {
        &self.text
    }
    pub fn text(&self) -> &String {
        &self.text
    }

    pub fn with_faint(mut self) -> Self {
        self.color = Some(catppuccin::OVERLAY0);
        self
    }
    pub fn with_underline(mut self) -> Self {
        self.underline = true;
        self
    }
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl HasLength for Text {
    fn length(&self) -> usize {
        self.length
    }
}
impl HasLength for [Text] {
    fn length(&self) -> usize {
        self.iter().map(|t| t.length()).sum()
    }
}
impl From<String> for Text {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}
impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Self::new(s.to_string())
    }
}
impl From<char> for Text {
    fn from(c: char) -> Self {
        Self::new(c.to_string())
    }
}
impl Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.text)
    }
}

fn render_text(out: &mut BufWriter<Stdout>, text: &Text) -> Result<()> {
    if text.underline {
        queue!(out, SetAttribute(Attribute::Underlined))?;
    }
    queue!(
        out,
        SetForegroundColor(text.color.unwrap_or(catppuccin::TEXT))
    )?;
    queue!(out, Print(&text.text))?;
    queue!(out, ResetColor, SetAttribute(Attribute::Reset))?;
    Ok(())
}

pub trait AsTextRef: HasLength {
    fn render(&self, out: &mut BufWriter<Stdout>) -> Result<()>;
}
impl AsTextRef for Text {
    fn render(&self, out: &mut BufWriter<Stdout>) -> Result<()> {
        render_text(out, self)
    }
}
impl<const N: usize> HasLength for [Text; N] {
    fn length(&self) -> usize {
        self.iter().map(|t| t.length()).sum()
    }
}
impl<const N: usize> AsTextRef for [Text; N] {
    fn render(&self, out: &mut BufWriter<Stdout>) -> Result<()> {
        for t in self {
            render_text(out, t)?;
        }
        Ok(())
    }
}
impl HasLength for Vec<Text> {
    fn length(&self) -> usize {
        self.iter().map(|t| t.length()).sum()
    }
}
impl AsTextRef for Vec<Text> {
    fn render(&self, out: &mut BufWriter<Stdout>) -> Result<()> {
        for t in self {
            render_text(out, t)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct LinePos {
    pub y: u16,
    pub x: u16,
    pub length: u16,
}

struct CursorPos {
    pub lines: Vec<LinePos>,
    pub cur_line: usize,
    pub cur_char_in_line: u16,
}

impl CursorPos {
    pub fn new() -> Self {
        Self {
            lines: Vec::new(),
            cur_line: 0,
            cur_char_in_line: 0,
        }
    }
    pub fn next(&mut self) -> (u16, u16) {
        let line = self.lines[self.cur_line];
        if self.cur_char_in_line < line.length - 1 {
            self.cur_char_in_line += 1;
        } else if self.cur_line + 1 < self.lines.len() {
            self.cur_line += 1;
            self.cur_char_in_line = 0;
        }
        self.cur_pos()
    }
    pub fn prev(&mut self) -> (u16, u16) {
        if self.cur_char_in_line > 0 {
            self.cur_char_in_line -= 1;
        } else if self.cur_line > 0 {
            self.cur_line -= 1;
            self.cur_char_in_line = self.lines[self.cur_line].length - 1;
        }
        self.cur_pos()
    }
    pub fn cur_pos(&self) -> (u16, u16) {
        let line = self.lines[self.cur_line];
        (line.x + self.cur_char_in_line, line.y)
    }
}

pub struct ToipeTui {
    stdout: BufWriter<Stdout>,
    cursor_pos: CursorPos,
    track_lines: bool,
    bottom_lines_len: usize,
}

type MaybeError<T = ()> = Result<T>;

impl ToipeTui {
    pub fn new() -> Self {
        terminal::enable_raw_mode().expect("Failed to enable raw mode");
        let mut out = BufWriter::new(stdout());
        execute!(out, SetCursorStyle::BlinkingBar).ok();
        Self {
            stdout: out,
            cursor_pos: CursorPos::new(),
            track_lines: false,
            bottom_lines_len: 0,
        }
    }

    pub fn reset(&mut self) {
        self.cursor_pos = CursorPos::new();
    }

    pub fn flush(&mut self) -> MaybeError {
        self.stdout.flush()?;
        Ok(())
    }

    pub fn reset_screen(&mut self) -> MaybeError {
        let (sizex, sizey) = size()?;
        queue!(
            self.stdout,
            Clear(ClearType::All),
            MoveTo(sizex / 2, sizey / 2)
        )?;
        self.flush()
    }

    /// Draw a line of text items centered at current cursor x position.
    /// `center_x` is the x we moved to before calling this — used for precise
    /// line-tracking without a round-trip flush+query each time.
    fn draw_line<T: AsTextRef>(&mut self, items: &[T], center_x: u16, y: u16) -> MaybeError {
        let len: usize = items.iter().map(|t| t.length()).sum();
        let len = len as u16;
        let left_pad = len / 2;

        // Move to start of text
        let start_x = center_x.saturating_sub(left_pad);
        queue!(self.stdout, MoveTo(start_x, y))?;

        // Record position for cursor tracking (no flush needed — we know exact pos)
        if self.track_lines {
            self.cursor_pos.lines.push(LinePos {
                x: start_x,
                y,
                length: len,
            });
        }

        for t in items {
            t.render(&mut self.stdout)?;
        }

        // Move back to start_x so cursor is predictable after each line
        queue!(self.stdout, MoveTo(start_x, y))?;
        Ok(())
    }

    pub fn display_lines<T: AsTextRef>(&mut self, lines: &[impl AsRef<[T]>]) -> MaybeError {
        let (sizex, sizey) = size()?;
        let n = lines.len() as u16;
        let top = (sizey / 2).saturating_sub(n / 2);
        for (i, line) in lines.iter().enumerate() {
            self.draw_line(line.as_ref(), sizex / 2, top + i as u16)?;
        }
        self.flush()
    }

    pub fn display_lines_bottom<T: AsTextRef>(&mut self, lines: &[impl AsRef<[T]>]) -> MaybeError {
        let (sizex, sizey) = size()?;
        let n = lines.len() as u16;
        self.bottom_lines_len = lines.len();
        let top = sizey.saturating_sub(n);
        for (i, line) in lines.iter().enumerate() {
            self.draw_line(line.as_ref(), sizex / 2, top + i as u16)?;
        }
        self.flush()
    }

    pub fn display_words(&mut self, words: &[String]) -> MaybeError<Vec<Text>> {
        self.reset();
        let mut current_len = 0u16;
        let mut max_word_len = 0usize;
        let mut line: Vec<String> = Vec::new();
        let mut lines: Vec<Text> = Vec::new();
        let (terminal_width, terminal_height) = size()?;
        let max_width = terminal_width * 2 / 5;
        const MAX_WORDS_PER_LINE: usize = 10;

        for word in words {
            max_word_len = std::cmp::max(max_word_len, word.len() + 1);
            let new_len = current_len + word.len() as u16 + 1;
            if line.len() < MAX_WORDS_PER_LINE && new_len <= max_width {
                line.push(word.clone());
                current_len += word.len() as u16 + 1;
            } else {
                lines.push(Text::from(line.join(" ") + " ").with_faint());
                line = vec![word.clone()];
                current_len = word.len() as u16 + 1;
            }
        }
        lines.push(Text::from(line.join(" ")).with_faint());

        max_word_len = std::cmp::max(max_word_len + 1, MIN_LINE_WIDTH);
        if lines.len() + self.bottom_lines_len + 2 > terminal_height as usize {
            return Err(ToipeError::from(format!(
                "Terminal height too short! Need {} lines, got {}",
                lines.len() + self.bottom_lines_len + 2,
                terminal_height,
            ))
            .into());
        } else if max_word_len > terminal_width as usize {
            return Err(ToipeError::from(format!(
                "Terminal too narrow! Need {} columns, got {}",
                max_word_len, terminal_width,
            ))
            .into());
        }

        let (sizex, sizey) = size()?;
        let n = lines.len() as u16;
        let top = (sizey / 2).saturating_sub(n / 2);

        self.track_lines = true;
        for (i, text_line) in lines.iter().enumerate() {
            self.draw_line(std::slice::from_ref(text_line), sizex / 2, top + i as u16)?;
        }
        self.flush()?;
        self.track_lines = false;

        if !self.cursor_pos.lines.is_empty() {
            self.move_to_cur_pos()?;
            self.flush()?;
        }
        Ok(lines)
    }

    pub fn display_raw_text(&mut self, text: &Text) -> MaybeError {
        render_text(&mut self.stdout, text)
    }

    pub fn hide_cursor(&mut self) -> MaybeError {
        queue!(self.stdout, Hide)?;
        self.flush()
    }
    pub fn show_cursor(&mut self) -> MaybeError {
        queue!(self.stdout, Show)?;
        self.flush()
    }

    pub fn replace_text(&mut self, text: Text) -> MaybeError {
        self.move_to_prev_char()?;
        render_text(&mut self.stdout, &text)?;
        self.move_to_cur_pos()
    }

    pub fn move_to_next_char(&mut self) -> MaybeError {
        let (x, y) = self.cursor_pos.next();
        queue!(self.stdout, MoveTo(x, y))?;
        Ok(())
    }
    pub fn move_to_prev_char(&mut self) -> MaybeError {
        let (x, y) = self.cursor_pos.prev();
        queue!(self.stdout, MoveTo(x, y))?;
        Ok(())
    }
    pub fn move_to_cur_pos(&mut self) -> MaybeError {
        if self.cursor_pos.lines.is_empty() {
            return Ok(());
        }
        let (x, y) = self.cursor_pos.cur_pos();
        queue!(self.stdout, MoveTo(x, y))?;
        Ok(())
    }
    pub fn current_line(&self) -> usize {
        self.cursor_pos.cur_line
    }
}

impl Default for ToipeTui {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ToipeTui {
    fn drop(&mut self) {
        execute!(
            self.stdout,
            Clear(ClearType::All),
            SetCursorStyle::SteadyBlock,
            MoveTo(0, 0),
            Show
        )
        .ok();
        self.stdout.flush().ok();
        terminal::disable_raw_mode().ok();
    }
}
