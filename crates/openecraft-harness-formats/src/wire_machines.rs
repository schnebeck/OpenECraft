//! Wire processing machine formats built on the wire processing list
//! ([`crate::harness_export::processing_rows`]): Komax (CSV), Schleuniger (XML) and
//! Rittal Wire Terminal (CSV), one row or element per wire in processing order. Every
//! row names its harness and both ends, so wires that share a number stay apart.
//!
//! The vendors publish no complete file specifications. The column and element layouts
//! below are the commonly documented shape of such import files (one wire per row with
//! length, colour, cross-section, stripping lengths, terminals and seals of both ends);
//! the exact headers of a machine's import profile are not confirmed from public
//! documentation and are mapped in the machine's own import settings.
//!
//! Every format carries the stable ID of each wire ([`crate::harness_export::wire_id`]), which
//! renumbering the wire keeps: Komax and Rittal in the last column `WireId`, Schleuniger in the
//! attribute `WireId` of each `<Wire>`. All three formats have a free place for it.
//!
//! The characters each machine takes in wire names and markings are declared by
//! [`komax_charset`], [`schleuniger_charset`] and [`rittal_charset`] (printable ASCII, the CSV
//! formats without their separator and quote; not confirmed by the vendors either). An export
//! profile with other characters writes the harness, the wire number, both ends, the name and the
//! marking of each wire in those ([`komax_in`]); without one they are written as the project has
//! them.

use crate::analysis::Analysis;
use crate::harness_export::processing_rows_with_ids;
use crate::model::Project;
use crate::xml::esc;
use openecraft_core::charset::{Changed, Charset};
use openecraft_parts::csv_escape;

// Indices into a row of `processing_rows` (the columns after `sequence`).
const HARNESS: usize = 0;
const WIRE: usize = 1;
const COLOR: usize = 4;
const SECTION: usize = 5;
const CUT: usize = 7;
const FROM: usize = 8;
const STRIP_FROM: usize = 9;
const TERMINAL_FROM: usize = 10;
const SEAL_FROM: usize = 11;
const TO: usize = 12;
const STRIP_TO: usize = 13;
const TERMINAL_TO: usize = 14;
const SEAL_TO: usize = 15;
const MARKING: usize = 16;
const ID: usize = 17;
// The unique name of the row ([`named`]).
const NAME: usize = 18;

/// Columns of the Komax list. `Wire` names the row by its harness and number in the
/// list: wire numbers repeat (a connection looped through several devices, wires
/// without a number, harnesses that reuse numbers), so the number is the `Marking`.
pub const KOMAX_COLUMNS: [&str; 16] = [
    "Nr", "Wire", "Harness", "From", "To", "Color", "CrossSection", "Length", "StripLeft", "TerminalLeft", "SealLeft", "StripRight", "TerminalRight",
    "SealRight", "Marking", "WireId",
];

/// Columns of the Rittal Wire Terminal list.
pub const RITTAL_COLUMNS: [&str; 11] = ["Nr", "Wire", "Color", "CrossSection", "Length", "From", "FerruleFrom", "To", "FerruleTo", "Marking", "WireId"];

/// Printable ASCII characters besides letters and digits, without `skip`.
fn printable_ascii(skip: &str) -> Charset {
    let extra = (' '..='~').filter(|c| !c.is_ascii_alphanumeric() && !skip.contains(*c)).collect();
    Charset { extra, replacement: '_', unicode: false, max_len: None, no_leading_digit: false, collapse: false }
}

/// The characters a Komax machine takes in wire names and markings.
pub fn komax_charset() -> Charset {
    printable_ascii(";\"")
}

/// The characters a Schleuniger machine takes in wire names and markings.
pub fn schleuniger_charset() -> Charset {
    printable_ascii("")
}

/// The characters a Rittal Wire Terminal takes in wire names and markings.
pub fn rittal_charset() -> Charset {
    printable_ascii(";\"")
}

/// The rows with the unique name of each last: its harness and number in the list ("-WH1-3").
/// With `charset` the harness, wire number, ends, marking and name are written in its characters (an
/// empty result as its replacement), and those typed in the project that changed are listed.
fn named(rows: Vec<Vec<String>>, charset: Option<&Charset>) -> (Vec<Vec<String>>, Vec<Changed>) {
    let mut changed: Vec<Changed> = Vec::new();
    let mut map = |text: &str, kept: bool| -> String {
        let Some(c) = charset else { return text.to_string() };
        let mut to = c.map(text);
        if to.is_empty() && !text.trim().is_empty() {
            to = c.replacement.to_string();
        }
        if kept && to != text && !changed.iter().any(|x| x.from == text) {
            changed.push(Changed { from: text.to_string(), to: to.clone() });
        }
        to
    };
    let rows = rows
        .into_iter()
        .enumerate()
        .map(|(i, mut r)| {
            let name = if r[HARNESS].is_empty() { (i + 1).to_string() } else { format!("{}-{}", r[HARNESS], i + 1) };
            for f in [HARNESS, WIRE, FROM, TO, MARKING] {
                r[f] = map(&r[f], true);
            }
            r.push(map(&name, false));
            r
        })
        .collect();
    (rows, changed)
}

/// One row per wire: its number in the list, its unique name if `keyed`, the fields.
fn csv(columns: &[&str], rows: &[Vec<String>], keyed: bool, fields: &[usize]) -> String {
    let mut out = columns.join(";") + "\n";
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&(i + 1).to_string());
        if keyed {
            out.push(';');
            out.push_str(&csv_escape(&r[NAME]));
        }
        for f in fields {
            out.push(';');
            out.push_str(&csv_escape(&r[*f]));
        }
        out.push('\n');
    }
    out
}

fn komax_rows(rows: &[Vec<String>]) -> String {
    let fields = [HARNESS, FROM, TO, COLOR, SECTION, CUT, STRIP_FROM, TERMINAL_FROM, SEAL_FROM, STRIP_TO, TERMINAL_TO, SEAL_TO, MARKING, ID];
    csv(&KOMAX_COLUMNS, rows, true, &fields)
}

fn rittal_rows(rows: &[Vec<String>]) -> String {
    csv(&RITTAL_COLUMNS, rows, false, &[WIRE, COLOR, SECTION, CUT, FROM, TERMINAL_FROM, TO, TERMINAL_TO, MARKING, ID])
}

fn schleuniger_rows(rows: &[Vec<String>]) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<WireProcessingList>\n");
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "  <Wire Nr=\"{}\" Name=\"{}\" Harness=\"{}\" From=\"{}\" To=\"{}\" Color=\"{}\" CrossSection=\"{}\" Length=\"{}\" Marking=\"{}\" WireId=\"{}\">\n",
            i + 1,
            esc(&r[NAME]),
            esc(&r[HARNESS]),
            esc(&r[FROM]),
            esc(&r[TO]),
            esc(&r[COLOR]),
            esc(&r[SECTION]),
            esc(&r[CUT]),
            esc(&r[MARKING]),
            esc(&r[ID])
        ));
        for (side, strip, terminal, seal) in [("Left", STRIP_FROM, TERMINAL_FROM, SEAL_FROM), ("Right", STRIP_TO, TERMINAL_TO, SEAL_TO)] {
            out.push_str(&format!("    <{side} Strip=\"{}\" Terminal=\"{}\" Seal=\"{}\"/>\n", esc(&r[strip]), esc(&r[terminal]), esc(&r[seal])));
        }
        out.push_str("  </Wire>\n");
    }
    out + "</WireProcessingList>\n"
}

/// The processing list as a Komax CSV (`;`).
pub fn komax(prj: &Project, an: &Analysis, tag: Option<&str>) -> Result<String, String> {
    komax_in(prj, an, tag, None).map(|r| r.0)
}

/// The processing list as a Schleuniger XML document.
pub fn schleuniger(prj: &Project, an: &Analysis, tag: Option<&str>) -> Result<String, String> {
    schleuniger_in(prj, an, tag, None).map(|r| r.0)
}

/// The processing list as a Rittal Wire Terminal CSV (`;`).
pub fn rittal(prj: &Project, an: &Analysis, tag: Option<&str>) -> Result<String, String> {
    rittal_in(prj, an, tag, None).map(|r| r.0)
}

/// [`komax`] with the names and markings in `charset` (an export profile), and those that changed.
pub fn komax_in(prj: &Project, an: &Analysis, tag: Option<&str>, charset: Option<&Charset>) -> Result<(String, Vec<Changed>), String> {
    let (rows, changed) = named(processing_rows_with_ids(prj, an, tag)?, charset);
    Ok((komax_rows(&rows), changed))
}

/// [`schleuniger`] with the names and markings in `charset`, and those that changed.
pub fn schleuniger_in(prj: &Project, an: &Analysis, tag: Option<&str>, charset: Option<&Charset>) -> Result<(String, Vec<Changed>), String> {
    let (rows, changed) = named(processing_rows_with_ids(prj, an, tag)?, charset);
    Ok((schleuniger_rows(&rows), changed))
}

/// [`rittal`] with the names and markings in `charset`, and those that changed.
pub fn rittal_in(prj: &Project, an: &Analysis, tag: Option<&str>, charset: Option<&Charset>) -> Result<(String, Vec<Changed>), String> {
    let (rows, changed) = named(processing_rows_with_ids(prj, an, tag)?, charset);
    Ok((rittal_rows(&rows), changed))
}

#[cfg(test)]
mod tests;
