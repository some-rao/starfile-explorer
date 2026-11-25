//! Ctrl+K command palette.
//!
//! This is a child module of `app` (declared with `#[path]`), so it can read the
//! application's private state without widening field visibility.
//!
//! The palette has two levels:
//!
//! * `Files` - the entry-oriented level. A leading symbol picks what it lists:
//!   nothing (or `;` / `;;`) searches entries in the current folder / its
//!   subfolders / this PC, `>` lists application commands, `/` jumps to a path
//!   and `@` lists recent folders. The prefix lives in the query text, so the
//!   mode can never drift away from what the user typed.
//! * `Actions` - the commands that apply to one highlighted entry. `→` enters
//!   this level, `←` (or backspace on an empty filter) returns to the results.
//!
//! Drawing uses the same theme palette, font family and pixel-rounded sizes as
//! the rest of the application (`pal`, `ui_font`, `text_size`), so the overlay
//! looks like another surface of the app rather than a separate dialog.

#[allow(unused_imports)]
use std::collections::HashSet;
#[allow(unused_imports)]
use std::path::{Path, PathBuf};
#[allow(unused_imports)]
use std::sync::atomic::Ordering;
#[allow(unused_imports)]
use std::time::{Duration, Instant};

#[allow(unused_imports)]
use egui::{
    Align2, Color32, FontId, Key, Margin, Modifiers, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};

#[allow(unused_imports)]
use crate::fsutil::{self, Entry};
#[allow(unused_imports)]
use crate::i18n;
#[allow(unused_imports)]
use crate::query::{Query, SearchScope};
#[allow(unused_imports)]
use crate::shell::Img;

mod collect;
mod commands;
mod control;
mod draw;
mod parse;
mod path;
mod rows;
mod score;
mod state;

#[cfg(test)]
mod tests;

pub(crate) use commands::*;
pub(crate) use parse::*;
pub(crate) use path::*;
pub(crate) use rows::*;
pub(crate) use score::*;
pub(crate) use state::*;
