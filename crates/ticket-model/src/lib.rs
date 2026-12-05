//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The tickets of the registry and the rules a move is refused by, read from the texts of the
//! registry's files by the typed registry. It opens no file and takes nothing from mockspace beyond the
//! registry, the one reader and the one check of a row. So the tickets tool, its makers and any page
//! built on this crate judge a move alike. The design is this crate's `DESIGN.md`.

pub mod choice;
pub mod contracts;
pub(crate) mod closed;
pub(crate) mod expressions;
pub mod gates;
pub mod gives;
pub mod heirs;
pub mod model;
pub mod options;
pub mod render;
pub mod rules;
pub mod schema;
pub mod stale;
pub mod tracks;

pub use heirs::{Heirs, Repointed};
pub use model::{Fields, Kind, Move, State, Store, Ticket};
pub use rules::Finding;
pub use stale::Tree;
