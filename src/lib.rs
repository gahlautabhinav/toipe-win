//! Toipe is a terminal-based typing test application.
pub mod config;
pub mod results;
pub mod textgen;
pub mod tui;
pub mod wordlists;

use std::path::PathBuf;
use std::time::Instant;

use config::ToipeConfig;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use results::ToipeResults;
use textgen::{PunctuatedWordSelector, RawWordSelector, WordSelector};
use tui::{catppuccin, Text, ToipeTui};
use wordlists::{BuiltInWordlist, OS_WORDLIST_PATH};

use anyhow::{Context, Result};

pub struct Toipe {
    tui: ToipeTui,
    text: Vec<Text>,
    words: Vec<String>,
    word_selector: Box<dyn WordSelector>,
    config: ToipeConfig,
}

#[derive(Debug)]
pub struct ToipeError {
    pub msg: String,
}

impl ToipeError {
    pub fn with_context(mut self, context: &str) -> Self {
        self.msg = context.to_owned() + &self.msg;
        self
    }
}

impl From<String> for ToipeError {
    fn from(error: String) -> Self {
        ToipeError { msg: error }
    }
}

impl std::fmt::Display for ToipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(format!("ToipeError: {}", self.msg).as_str())
    }
}

impl std::error::Error for ToipeError {}

fn read_key() -> Result<KeyEvent> {
    loop {
        match event::read()? {
            Event::Key(key) if key.kind == event::KeyEventKind::Press => return Ok(key),
            _ => {}
        }
    }
}

impl Toipe {
    pub fn new(config: ToipeConfig) -> Result<Self> {
        let mut word_selector: Box<dyn WordSelector> = if let Some(wordlist_path) =
            config.wordlist_file.clone()
        {
            Box::new(
                RawWordSelector::from_path(PathBuf::from(wordlist_path.clone())).with_context(
                    || format!("reading the word list from given path '{}'", wordlist_path),
                )?,
            )
        } else if let Some(word_list) = config.wordlist.contents() {
            Box::new(
                RawWordSelector::from_string(word_list.to_string()).with_context(|| {
                    format!("reading the built-in word list {:?}", config.wordlist)
                })?,
            )
        } else if let BuiltInWordlist::OS = config.wordlist {
            Box::new(
                RawWordSelector::from_path(PathBuf::from(OS_WORDLIST_PATH)).with_context(|| {
                    format!(
                        "reading from the OS wordlist at path '{}'. See https://en.wikipedia.org/wiki/Words_(Unix)",
                        OS_WORDLIST_PATH
                    )
                })?,
            )
        } else {
            return Err(ToipeError::from("Undefined word list or path.".to_owned()))?;
        };

        if config.punctuation {
            word_selector = Box::new(PunctuatedWordSelector::from_word_selector(
                word_selector,
                0.15,
            ));
        }

        let mut toipe = Toipe {
            tui: ToipeTui::new(),
            words: Vec::new(),
            text: Vec::new(),
            word_selector,
            config,
        };

        toipe.restart()?;
        Ok(toipe)
    }

    pub fn restart(&mut self) -> Result<()> {
        self.tui.reset_screen()?;
        self.words = self.word_selector.new_words(self.config.num_words)?;
        self.tui.display_lines_bottom(&[&[
            Text::from("ctrl-r").with_color(catppuccin::BLUE),
            Text::from(" to restart, ").with_faint(),
            Text::from("ctrl-c").with_color(catppuccin::BLUE),
            Text::from(" to quit ").with_faint(),
        ] as &[Text]])?;
        self.show_words()?;
        Ok(())
    }

    fn show_words(&mut self) -> Result<()> {
        self.text = self.tui.display_words(&self.words)?;
        Ok(())
    }

    pub fn test(&mut self) -> Result<(bool, ToipeResults)> {
        let mut input = Vec::<char>::new();
        let original_text: Vec<char> = self.text.iter().flat_map(|t| t.text().chars()).collect();
        let mut num_errors = 0;
        let mut num_chars_typed = 0;

        enum TestStatus {
            NotDone,
            Done,
            Quit,
            Restart,
        }
        impl TestStatus {
            fn to_process_more_keys(&self) -> bool {
                matches!(self, TestStatus::NotDone)
            }
            fn to_display_results(&self) -> bool {
                matches!(self, TestStatus::Done)
            }
            fn to_restart(&self) -> bool {
                matches!(self, TestStatus::Restart)
            }
        }

        let process_key = |key: KeyEvent,
                           tui: &mut ToipeTui,
                           input: &mut Vec<char>,
                           num_errors: &mut usize,
                           num_chars_typed: &mut usize|
         -> Result<TestStatus> {
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            match key.code {
                KeyCode::Char('c') if ctrl => return Ok(TestStatus::Quit),
                KeyCode::Char('r') if ctrl => return Ok(TestStatus::Restart),
                KeyCode::Char('w') if ctrl => {
                    while !matches!(input.last(), Some(' ') | None) {
                        if input.pop().is_some() {
                            tui.replace_text(Text::from(original_text[input.len()]).with_faint())?;
                        }
                    }
                }
                KeyCode::Char(c) if !ctrl => {
                    input.push(c);
                    if input.len() >= original_text.len() {
                        return Ok(TestStatus::Done);
                    }
                    *num_chars_typed += 1;
                    if original_text[input.len() - 1] == c {
                        tui.display_raw_text(&Text::from(c).with_color(catppuccin::GREEN))?;
                        tui.move_to_next_char()?;
                    } else {
                        tui.display_raw_text(
                            &Text::from(original_text[input.len() - 1])
                                .with_underline()
                                .with_color(catppuccin::RED),
                        )?;
                        tui.move_to_next_char()?;
                        *num_errors += 1;
                    }
                }
                KeyCode::Backspace if input.pop().is_some() => {
                    tui.replace_text(Text::from(original_text[input.len()]).with_faint())?;
                }
                _ => {}
            }
            tui.flush()?;
            Ok(TestStatus::NotDone)
        };

        let first_key = read_key()?;
        let started_at = Instant::now();
        let mut status = process_key(
            first_key,
            &mut self.tui,
            &mut input,
            &mut num_errors,
            &mut num_chars_typed,
        )?;

        while status.to_process_more_keys() {
            let key = read_key()?;
            status = process_key(
                key,
                &mut self.tui,
                &mut input,
                &mut num_errors,
                &mut num_chars_typed,
            )?;
        }

        let ended_at = Instant::now();

        let (final_chars_typed_correctly, final_uncorrected_errors) = input
            .iter()
            .zip(original_text.iter())
            .fold((0, 0), |(ok, err), (typed, orig)| {
                if typed == orig {
                    (ok + 1, err)
                } else {
                    (ok, err + 1)
                }
            });

        let results = ToipeResults {
            total_words: self.words.len(),
            total_chars_typed: num_chars_typed,
            total_chars_in_text: input.len(),
            total_char_errors: num_errors,
            final_chars_typed_correctly,
            final_uncorrected_errors,
            started_at,
            ended_at,
        };

        let to_restart = if status.to_display_results() {
            self.display_results(results.clone())?
        } else {
            status.to_restart()
        };

        Ok((to_restart, results))
    }

    fn display_results(&mut self, results: ToipeResults) -> Result<bool> {
        self.tui.reset_screen()?;
        self.tui.display_lines(&[
            vec![Text::from(format!(
                "Took {}s for {} words of {}",
                results.duration().as_secs(),
                results.total_words,
                self.config.text_name()
            ))],
            vec![
                Text::from(format!("Accuracy: {:.1}%", results.accuracy() * 100.0))
                    .with_color(catppuccin::MAUVE),
            ],
            vec![Text::from(format!(
                "Mistakes: {} out of {} characters",
                results.total_char_errors, results.total_chars_in_text
            ))],
            vec![
                Text::from("Speed: "),
                Text::from(format!("{:.1} wpm", results.wpm())).with_color(catppuccin::GREEN),
                Text::from(" (words per minute)"),
            ],
        ])?;
        self.tui.display_lines_bottom(&[&[
            Text::from("ctrl-r").with_color(catppuccin::BLUE),
            Text::from(" to restart, ").with_faint(),
            Text::from("ctrl-c").with_color(catppuccin::BLUE),
            Text::from(" to quit ").with_faint(),
        ] as &[Text]])?;
        self.tui.hide_cursor()?;

        let mut to_restart: Option<bool> = None;
        while to_restart.is_none() {
            let key = read_key()?;
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            match key.code {
                KeyCode::Char('r') if ctrl => to_restart = Some(true),
                KeyCode::Char('c') if ctrl => to_restart = Some(false),
                _ => {}
            }
        }

        self.tui.show_cursor()?;
        Ok(to_restart.unwrap_or(false))
    }
}
