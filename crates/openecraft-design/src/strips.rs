//! Terminal strips: terminal order, renumbering, jumpers (plug-in, saddle and wire
//! jumpers, level bridges), multi-level terminals, spare terminals, the part of every terminal and
//! the layout of the strip on the rail.

use openecraft_i18n::{tr, tr_fmt};
use crate::model::*;
use crate::netlist::{PinRef, pin_designation, Netlist};
use crate::parts::FnKind;
use crate::symbols::Func;

/// A terminal of a strip as placed in the schematic.
#[derive(Clone, Debug, PartialEq)]
pub struct Terminal {
    pub page: usize,
    pub sym: usize,
    pub id: u64,
    pub label: String,
    /// Level of a multi-level block (1 = bottom).
    pub level: u8,
    /// What jumpers and references call it ([`Project::terminal_key`]): `label`, or
    /// `label@level` for a terminal on an upper level of a block of its own designation.
    pub key: String,
}

fn is_terminal(prj: &Project, s: &SymbolInst) -> bool {
    prj.symbol(&s.sym).map(|d| s.func(&d)) == Some(Func::Terminal)
}

/// The most spare terminals a strip can have.
pub const MAX_SPARES: u32 = 1000;

/// Adds a spare terminal (not in the schematic) at the end of `strip` and returns its
/// designation; the navigator places it into a page like the others.
pub fn add_spare(prj: &mut Project, strip: &str) -> Result<String, String> {
    if !strip_tags(prj).iter().any(|t| t == strip) {
        return Err(tr_fmt!("No terminal strip {}", strip));
    }
    let data = prj.strips.entry(strip.to_string()).or_default();
    if data.spares >= MAX_SPARES {
        return Err(tr_fmt!("Strip {} already has {} spare terminals", strip, MAX_SPARES));
    }
    data.spares += 1;
    let last = strip_layout(prj, strip).into_iter().rev().find_map(|e| match e.kind {
        ElementKind::Spare(label) => Some(label),
        _ => None,
    });
    Ok(last.unwrap_or_default())
}

/// Tags of all terminal strips.
pub fn strip_tags(prj: &Project) -> Vec<String> {
    let mut v: Vec<String> =
        prj.pages.iter().flat_map(|p| p.symbols.iter()).filter(|s| is_terminal(prj, s) && !s.tag.is_empty()).map(|s| s.tag.clone()).collect();
    v.extend(prj.strips.keys().cloned());
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v
}

/// The terminal a symbol is, on any page; none for another symbol.
pub fn terminal_at(prj: &Project, page: usize, sym: usize) -> Option<Terminal> {
    let s = prj.pages.get(page)?.symbols.get(sym).filter(|s| is_terminal(prj, s))?;
    Some(Terminal { page, sym, id: s.id, label: s.label.clone(), level: s.own_level().unwrap_or(1), key: prj.terminal_key(s) })
}

/// Terminals of a strip on the analysed pages in strip order: by the keys of their symbols
/// ([`SymbolInst::sort_key`]), a terminal without one placed by designation among the keyed
/// ones ([`terminal_order::sort`]), then schematic order.
pub fn terminals(prj: &Project, strip: &str) -> Vec<Terminal> {
    terminals_where(prj, |tag| tag == strip).remove(strip).unwrap_or_default()
}

/// The terminals of the strips `want` takes, by strip, each as [`terminals`] gives them: one walk
/// of the pages for all of them.
fn terminals_where(prj: &Project, want: impl Fn(&str) -> bool) -> std::collections::HashMap<String, Vec<Terminal>> {
    // The symbols of the strips by ID on any page, for the bases of the blocks: the key of a
    // terminal ([`Project::terminal_key`]) without a search of every page for each.
    let mut ids: std::collections::HashMap<(u64, &str), &SymbolInst> = std::collections::HashMap::new();
    let mut found: Vec<(usize, usize, &SymbolInst)> = Vec::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        let analysed = prj.analysed(pg);
        for (si, s) in pg.symbols.iter().enumerate().filter(|(_, s)| want(s.tag.as_str())) {
            ids.entry((s.id, s.tag.as_str())).or_insert(s);
            if analysed && is_terminal(prj, s) {
                found.push((pi, si, s));
            }
        }
    }
    let mut out: std::collections::HashMap<String, Vec<Terminal>> = std::collections::HashMap::new();
    for (page, sym, s) in found {
        let base = ids.get(&(s.block, s.tag.as_str())).filter(|_| s.block != s.id).map(|b| b.label.as_str());
        let t = Terminal { page, sym, id: s.id, label: s.label.clone(), level: s.own_level().unwrap_or(1), key: crate::model::terminal_blocks::key(s, base) };
        out.entry(s.tag.clone()).or_default().push(t);
    }
    for v in out.values_mut() {
        sort_terminals(prj, v);
    }
    out
}

/// Sorts terminals in strip order ([`terminals`]).
fn sort_terminals(prj: &Project, v: &mut Vec<Terminal>) {
    terminal_order::sort(v, |t| prj.pages[t.page].symbols[t.sym].sort_key.as_str(), |t| &t.label, |a, b| natural_cmp(&a.label, &b.label).then(a.level.cmp(&b.level)).then((a.page, a.sym).cmp(&(b.page, b.sym))));
}

/// Gives the symbols `order` (in their new order) the keys after a move of the `moved` ones
/// ([`terminal_order::keys_after_move`]): a keyed symbol that did not move keeps its key.
fn store_order(prj: &mut Project, order: &[(usize, usize)], moved: &[bool]) {
    let keys: Vec<String> = order.iter().map(|&(p, s)| prj.pages[p].symbols[s].sort_key.clone()).collect();
    for (&(p, s), key) in order.iter().zip(terminal_order::keys_after_move(&keys, moved)) {
        prj.pages[p].symbols[s].sort_key = key;
    }
}

/// Puts the terminals of `strip` with the designations `order` in that order, as `set_strip`
/// does: they get keys, the others none, so that those take their places by designation among
/// them; an empty order sorts the strip by designation.
pub fn set_order(prj: &mut Project, strip: &str, order: &[String]) {
    let list = terminals(prj, strip);
    let mut listed: Vec<&Terminal> = list.iter().filter(|t| order.contains(&t.label)).collect();
    listed.sort_by_key(|t| order.iter().position(|o| *o == t.label));
    let keys = openecraft_model::sort_key::spread(listed.len());
    for t in &list {
        let key = listed.iter().position(|l| (l.page, l.sym) == (t.page, t.sym)).map(|i| keys[i].clone()).unwrap_or_default();
        prj.pages[t.page].symbols[t.sym].sort_key = key;
    }
}

/// The designations of a strip in the units that move together, in strip order: the
/// blocks on the rail with all their levels. `list`: its [`terminals`].
fn order_blocks(prj: &Project, strip: &str, list: &[Terminal]) -> Vec<Vec<String>> {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for e in terminal_elements(prj, strip).iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_))) {
        let keys = e.designations();
        let mut labels: Vec<String> = list.iter().filter(|t| keys.contains(&t.key.as_str())).map(|t| t.label.clone()).collect();
        if e.bottom_free {
            labels.insert(0, e.kind.title());
        }
        labels.retain(|l| !blocks.iter().flatten().any(|b| b == l));
        labels.dedup();
        if !labels.is_empty() {
            blocks.push(labels);
        }
    }
    blocks
}

/// Moves terminal `terminal` (a designation, or the key of a terminal on a level set on
/// its symbol: `3@2`) before terminal `before`, or to the end of the strip (`None`), and
/// stores the order. A terminal is found by its key or designation as written, else by
/// the one without blanks around it. A terminal moves with its whole block; before a
/// terminal of its own block it stays. Nothing is
/// renumbered, and only the keys of the moved symbols change (and those of terminals without a
/// key, which keep their places).
pub fn move_before(prj: &mut Project, strip: &str, terminal: &str, before: Option<&str>) -> Result<(), String> {
    let list = terminals(prj, strip);
    let designation = |key: &str| {
        let exact = list.iter().find(|t| t.key == key).or_else(|| list.iter().find(|t| t.label == key));
        let trimmed = || list.iter().find(|t| t.key.trim() == key.trim()).or_else(|| list.iter().find(|t| t.label.trim() == key.trim()));
        exact.or_else(trimmed).map(|t| t.label.clone()).ok_or_else(|| tr_fmt!("No terminal {} on strip {}", key, strip))
    };
    let label = designation(terminal)?;
    let before = before.map(designation).transpose()?;
    let mut blocks = order_blocks(prj, strip, &list);
    let Some(i) = blocks.iter().position(|b| b.contains(&label)) else { return Ok(()) };
    let at = before.and_then(|b| blocks.iter().position(|x| x.contains(&b)));
    let moving = blocks[i].clone();
    if move_in_list(&mut blocks, i, at) {
        let block_of = |t: &Terminal| blocks.iter().position(|b| b.contains(&t.label)).unwrap_or(blocks.len());
        let mut order: Vec<&Terminal> = list.iter().collect();
        order.sort_by_key(|t| block_of(t));
        let moved: Vec<bool> = order.iter().map(|t| moving.contains(&t.label)).collect();
        store_order(prj, &order.iter().map(|t| (t.page, t.sym)).collect::<Vec<_>>(), &moved);
    }
    Ok(())
}

/// Where the up and down buttons move terminal `index` (in strip order): its designation
/// and the terminal to put it before (`None`: the end), one block up or down; `None` when
/// it cannot move that way.
pub fn step(prj: &Project, strip: &str, index: usize, up: bool) -> Option<(String, Option<String>)> {
    let list = terminals(prj, strip);
    let label = list.get(index)?.label.clone();
    let blocks = order_blocks(prj, strip, &list);
    let i = blocks.iter().position(|b| b.contains(&label))?;
    let (_, before) = list_step(&(0..blocks.len()).collect::<Vec<_>>(), i, up)?;
    Some((label, before.map(|k| blocks[k][0].clone())))
}

/// Levels of multi-level terminals: 1 (bottom) to 9.
pub const MAX_LEVEL: u8 = MAX_TERMINAL_LEVEL;

/// Designation and level of a key typed by hand (`3`, `3@2`), as every front end reads
/// it ([`parse_terminal_key`]).
pub fn parse_key(text: &str) -> (&str, Option<u8>) {
    parse_terminal_key(text)
}

/// The key of a terminal symbol with designation `label` and level `level` of its own.
pub fn key_of(label: &str, level: Option<u8>) -> String {
    SymbolInst { label: label.to_string(), level, ..Default::default() }.terminal_key()
}

/// The jumper numbers follow the strip order by themselves ([`chains`]): nothing to renumber, so
/// it changes nothing and returns 0. Kept for scripts written before (roadmap 2.21 PR 4).
pub fn renumber_jumpers(_prj: &mut Project, _strip: &str) -> usize {
    0
}

/// Numbers the terminals 1, 2, 3 … in strip order; terminals with a non-numeric
/// designation (e.g. PE) keep it. Jumpers stay on their terminals; the order is on the keys of the symbols,
/// which stay (a terminal without a key in a strip with keys gets one, so that its new
/// designation does not move it). Returns the number of changed designations.
pub fn renumber(prj: &mut Project, strip: &str) -> usize {
    let list = terminals(prj, strip);
    let keyed = |t: &Terminal| !prj.pages[t.page].symbols[t.sym].sort_key.is_empty();
    if list.iter().any(keyed) && !list.iter().all(keyed) {
        store_order(prj, &list.iter().map(|t| (t.page, t.sym)).collect::<Vec<_>>(), &vec![false; list.len()]);
    }
    let mut n = 0;
    let mut changed = 0;
    // Designation before and after of the terminal before.
    let mut last: Option<(&str, String)> = None;
    for t in &list {
        if !t.label.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // A terminal on an upper level set on its symbol stays on the block of its
        // designation: it takes the new designation of the terminal before if that had
        // the same one, else it starts a block with a number of its own.
        let new = match &last {
            Some((old, new)) if t.key != t.label && *old == t.label => new.clone(),
            _ => {
                n += 1;
                n.to_string()
            }
        };
        last = Some((t.label.as_str(), new.clone()));
        if t.label != new {
            prj.pages[t.page].symbols[t.sym].label = new;
            changed += 1;
        }
    }
    changed
}

// A terminal on an upper level stands on a block: the terminal its symbol names
// (`SymbolInst::block`), which keeps it there whatever its designation or place becomes. A
// change of a level puts it on the block it stood on, else that of a terminal with its
// designation, else that of the terminal before it in strip order. A symbol level is 2 to 9;
// level 1 is no level, and takes it off its block. A change that would give two symbols one
// key is refused (they would be one terminal); a new designation that another terminal has
// already is taken, as it always was, and the check of designations used twice reports it.

/// The terminal at the bottom of the block terminal `id` stands on among `list` (itself when
/// it stands on none there).
fn root(prj: &Project, list: &[Terminal], id: u64) -> u64 {
    let mut id = id;
    for _ in 0..=MAX_LEVEL {
        let Some(t) = list.iter().find(|t| t.id == id) else { break };
        let block = prj.pages[t.page].symbols[t.sym].block;
        if block == 0 || block == id || !list.iter().any(|o| o.id == block) {
            break;
        }
        id = block;
    }
    id
}

/// The terminal at the bottom of the block terminal `list[i]` stands on, if it stands on one:
/// that of its [`SymbolInst::block`] in `list`, or for a terminal on an upper level without one
/// (made by code that sets the level alone) that of the first terminal of its designation before
/// it, as levels on symbols always were.
fn base_of(prj: &Project, list: &[Terminal], i: usize) -> Option<u64> {
    let t = &list[i];
    if t.level < 2 {
        return None;
    }
    let block = prj.pages[t.page].symbols[t.sym].block;
    let base = if block != 0 && list.iter().any(|o| o.id == block) {
        root(prj, list, block)
    } else {
        root(prj, list, list[..i].iter().find(|o| o.label == t.label)?.id)
    };
    (base != t.id).then_some(base)
}

/// The block symbol `(page, sym)` of `list` goes on when it gets an upper level (0: one of its
/// own) with designation `label`: the one it stands on, else that of the first other terminal
/// with that designation, else (`before`, as the terminal strip window sets a level) that of
/// the terminal before it; `symbols` (those that change with it) are none of them.
fn block_for(prj: &Project, list: &[Terminal], page: usize, sym: usize, symbols: &[(usize, usize)], label: &str, before: bool) -> u64 {
    let s = &prj.pages[page].symbols[sym];
    let other = |t: &&Terminal| !symbols.contains(&(t.page, t.sym));
    if s.block != 0 && list.iter().filter(other).any(|t| t.id == s.block) {
        return root(prj, list, s.block);
    }
    if let Some(t) = list.iter().filter(other).find(|t| t.label == label) {
        return root(prj, list, t.id);
    }
    let Some(i) = list.iter().position(|t| (t.page, t.sym) == (page, sym)).filter(|_| before) else { return 0 };
    list[..i].iter().rev().find(other).map_or(0, |t| root(prj, list, t.id))
}

/// The key a terminal with designation `label` on `level` (`None`: 1) on `block` would have
/// ([`Project::terminal_key`]).
fn key_on(list: &[Terminal], label: &str, level: Option<u8>, block: u64) -> String {
    match list.iter().find(|t| t.id == block) {
        Some(b) if level.is_some() && b.label != label => label.to_string(),
        _ => key_of(label, level),
    }
}

/// Whether the symbols `symbols` (all of one key) of `strip` may become designation
/// `label` with level `level` of their own (`None`: none) on the block [`block_for`] gives.
/// Nothing changes.
fn check_change(prj: &Project, strip: &str, symbols: &[(usize, usize)], label: &str, level: Option<u8>, before: bool) -> Result<(), String> {
    let (page, sym) = symbols[0];
    let level_changes = prj.pages[page].symbols[sym].own_level() != level;
    if let Some(l) = level {
        if !(2..=MAX_LEVEL).contains(&l) {
            return Err(tr_fmt!("Not a terminal key: {} (the level after @ is 2 to 9)", format!("{label}@{l}")));
        }
    }
    let list = terminals(prj, strip);
    let block = if level.is_some() { block_for(prj, &list, page, sym, symbols, label, before) } else { 0 };
    let key = key_on(&list, label, level, block);
    let touches_level = level.is_some() || level_changes;
    if touches_level && list.iter().any(|t| t.key == key && !symbols.contains(&(t.page, t.sym))) {
        return Err(tr_fmt!("{}: terminal {} exists already; a second symbol on that level would be the same terminal", strip, key));
    }
    Ok(())
}

/// Makes the symbols `symbols` (all of one key) designation `label` with level `level`
/// of their own after [`check_change`], on the block [`block_for`] gives (none for level 1).
/// The symbol keeps its key, so its place, and its jumpers.
fn apply_change(prj: &mut Project, strip: &str, symbols: &[(usize, usize)], label: &str, level: Option<u8>, before: bool) {
    let (page, sym) = symbols[0];
    let list = terminals(prj, strip);
    let block = if level.is_some() { block_for(prj, &list, page, sym, symbols, label, before) } else { 0 };
    for &(page, sym) in symbols {
        let s = &mut prj.pages[page].symbols[sym];
        s.label = label.to_string();
        s.level = level;
        s.block = block;
    }
}

/// A terminal symbol (page, index), the designation and the own level a key asks for.
type Keyed = (usize, usize, String, Option<u8>);

/// The terminal symbol `id` of `strip` and the designation and own level (`None`: none)
/// key `key` asks for, if it has a level (`3@2`, `3@1` for none) or the symbol shows one in
/// its key; `Ok(None)` for a bare designation of a symbol whose key is its designation (also
/// one on the block of a terminal with another designation, which keeps its level). Refused
/// for a symbol that is not a terminal of the strip on a schematic page.
fn keyed(prj: &Project, strip: &str, id: u64, key: &str) -> Result<Option<Keyed>, String> {
    let (label, level) = parse_key(key);
    // What is shown is the key: a bare designation on a symbol whose key shows its level
    // takes that level back to 1.
    let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == id && s.tag == strip);
    let shows = s.is_some_and(|s| s.own_level().is_some() && prj.terminal_key(s) != s.label);
    let Some(level) = level.or(shows.then_some(1)) else { return Ok(None) };
    let Some(t) = terminals(prj, strip).into_iter().find(|t| t.id == id) else {
        return Err(if s.is_some() { tr_fmt!("{}: only terminals on schematic pages have levels ({})", strip, key) } else { tr_fmt!("No terminal {} on strip {}", id, strip) });
    };
    Ok(Some((t.page, t.sym, label.to_string(), (level > 1).then_some(level))))
}

/// Gives terminal symbol `id` of `strip` the key `key` (see [`parse_key`]). A bare
/// designation (`7`) of a symbol whose key is its designation is the label alone, as it
/// always was: nothing else moves and nothing is checked. A key with a level (`7@2`;
/// `7@1` removes the level), or a bare designation of a symbol whose key shows its level
/// (which takes it back to 1, as the key it shows), changes designation, level, block and
/// jumper in one checked step: a refused change leaves the project as it was, and only
/// terminals of the schematic have levels. Returns whether something changed. The front
/// ends call it through `panel::set_terminal_key`, which also fits a placed strip to its
/// blocks after a change of level.
pub fn set_key(prj: &mut Project, strip: &str, id: u64, key: &str) -> Result<bool, String> {
    let Some((page, sym, label, level)) = keyed(prj, strip, id, key)? else {
        let s = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.id == id && s.tag == strip);
        let s = s.ok_or_else(|| tr_fmt!("No terminal {} on strip {}", id, strip))?;
        if s.label == key {
            return Ok(false);
        }
        s.label = key.to_string();
        return Ok(true);
    };
    let s = &prj.pages[page].symbols[sym];
    if s.label == label && s.own_level() == level {
        return Ok(false);
    }
    check_change(prj, strip, &[(page, sym)], &label, level, false)?;
    apply_change(prj, strip, &[(page, sym)], &label, level, false);
    Ok(true)
}

/// Gives a terminal symbol just placed its key, as [`set_key`] does, but takes nothing
/// over that its first designation had: no jumper, no block it stood on, no place in the
/// order (no key: it takes its place by designation).
pub fn set_key_of_new(prj: &mut Project, strip: &str, id: u64, key: &str) -> Result<(), String> {
    if let Some(s) = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.id == id) {
        s.sort_key.clear();
        s.block = 0;
    }
    let Some((page, sym, label, level)) = keyed(prj, strip, id, key)? else {
        if let Some(s) = prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.id == id) {
            s.label = key.to_string();
        }
        return Ok(());
    };
    check_change(prj, strip, &[(page, sym)], &label, level, false)?;
    let list = terminals(prj, strip);
    let block = if level.is_some() { block_for(prj, &list, page, sym, &[(page, sym)], &label, false) } else { 0 };
    let s = &mut prj.pages[page].symbols[sym];
    s.label = label;
    s.level = level;
    s.block = block;
    Ok(())
}

/// Gives terminal symbol `(page, sym)` of `strip` the designation `new`, as the terminal
/// strip window does. One whose key shows its level keeps it, checked as [`set_key`] checks;
/// any other is renamed exactly as the window always did; both keep their places, blocks and
/// jumpers.
pub fn relabel(prj: &mut Project, strip: &str, page: usize, sym: usize, new: &str) -> Result<(), String> {
    let s = &prj.pages[page].symbols[sym];
    let old_key = prj.terminal_key(s);
    if let Some(level) = s.own_level().filter(|_| old_key != s.label) {
        check_change(prj, strip, &[(page, sym)], new, Some(level), true)?;
        apply_change(prj, strip, &[(page, sym)], new, Some(level), true);
        return Ok(());
    }
    prj.pages[page].symbols[sym].label = new.to_string();
    Ok(())
}

/// Whether terminal symbol `(page, sym)` may move to strip `strip` (a new tag): one with
/// a level of its own only where its key is free there.
pub fn check_strip_change(prj: &Project, page: usize, sym: usize, strip: &str) -> Result<(), String> {
    let s = &prj.pages[page].symbols[sym];
    match s.own_level() {
        Some(level) if s.tag != strip => check_change(prj, strip, &[(page, sym)], &s.label, Some(level), false),
        _ => Ok(()),
    }
}

/// Puts terminal symbol `(page, sym)` of `strip` on `level` ([`SymbolInst::level`]; level
/// 1 is none) and its block (see above): one with no other terminal of its designation
/// starts a block of its own. Refused where another symbol has that key already.
pub fn set_symbol_level(prj: &mut Project, strip: &str, page: usize, sym: usize, level: u8) -> Result<(), String> {
    set_levels(prj, strip, &[(page, sym)], level, false)
}

/// Puts every symbol of terminal `key` (`3@2`) on `level`, as [`set_symbol_level`]
/// does for one: the terminal moves with all its symbols and its jumper. As in the
/// terminal strip window, one with no other terminal of its designation goes on the block
/// of the terminal before it.
pub fn set_key_level(prj: &mut Project, strip: &str, key: &str, level: u8) -> Result<(), String> {
    let symbols: Vec<(usize, usize)> = terminals(prj, strip).into_iter().filter(|t| t.key == key).map(|t| (t.page, t.sym)).collect();
    set_levels(prj, strip, &symbols, level, true)
}

/// Puts the symbols `symbols`, all of one key, on `level` (see [`block_for`] for `before`).
fn set_levels(prj: &mut Project, strip: &str, symbols: &[(usize, usize)], level: u8, before: bool) -> Result<(), String> {
    let Some(&(page, sym)) = symbols.first() else { return Ok(()) };
    let now = terminals(prj, strip).into_iter().find(|t| (t.page, t.sym) == (page, sym)).map(|t| t.level);
    if now == Some(level.max(1)) {
        return Ok(());
    }
    let label = prj.pages[page].symbols[sym].label.clone();
    let level = (level > 1).then_some(level);
    check_change(prj, strip, symbols, &label, level, before)?;
    apply_change(prj, strip, symbols, &label, level, before);
    Ok(())
}

/// A jumper of a strip as its links make it ([`StripData::links`]): the terminals one chain of
/// links joins, numbered 1 … n in strip order of their first terminal.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub number: u32,
    /// The kind of its first link.
    pub kind: JumperKind,
    /// Its terminals (symbol IDs) in strip order.
    pub ids: Vec<u64>,
    /// Their keys in strip order, each once.
    pub keys: Vec<String>,
    /// Its links, as indexes into [`StripData::links`].
    pub links: Vec<usize>,
}

/// The jumpers of `strip` as chains of their links, in strip order; a link with an end that is no
/// terminal of the strip on the analysed pages joins nothing ([`link_problems`]).
pub fn chains(prj: &Project, strip: &str) -> Vec<Chain> {
    match prj.strips.get(strip).filter(|d| !d.links.is_empty()) {
        Some(data) => chains_of(&terminals(prj, strip), &data.links),
        None => Vec::new(),
    }
}

/// The chains of `links` among the terminals `list` (in strip order).
fn chains_of(list: &[Terminal], links: &[JumperLink]) -> Vec<Chain> {
    let at: std::collections::HashMap<u64, usize> = list.iter().enumerate().rev().map(|(i, t)| (t.id, i)).collect();
    let mut parent: Vec<usize> = (0..list.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let ends = |l: &JumperLink| Some((*at.get(&l.a.symbol)?, *at.get(&l.b.symbol)?));
    for (a, b) in links.iter().filter_map(ends) {
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        parent[ra.max(rb)] = ra.min(rb);
    }
    let mut by_root: std::collections::BTreeMap<usize, Chain> = std::collections::BTreeMap::new();
    for (li, (a, b)) in links.iter().enumerate().filter_map(|(li, l)| Some((li, ends(l)?))) {
        let r = root(&mut parent, a);
        let c = by_root.entry(r).or_insert_with(|| Chain { number: 0, kind: links[li].kind, ids: Vec::new(), keys: Vec::new(), links: Vec::new() });
        c.links.push(li);
        for i in [a, b] {
            if !c.ids.contains(&list[i].id) {
                c.ids.push(list[i].id);
            }
        }
    }
    let mut out: Vec<Chain> = by_root.into_values().collect();
    for c in &mut out {
        c.ids.sort_by_key(|id| at[id]);
        c.kind = c.links.iter().map(|&li| (ends(&links[li]).map_or(usize::MAX, |(a, b)| a.min(b)), links[li].kind)).min_by_key(|x| x.0).map_or(c.kind, |x| x.1);
        for id in &c.ids {
            let key = &list[at[id]].key;
            if !c.keys.contains(key) {
                c.keys.push(key.clone());
            }
        }
    }
    out.sort_by_key(|c| c.ids.first().map(|id| at[id]));
    for (i, c) in out.iter_mut().enumerate() {
        c.number = i as u32 + 1;
    }
    out
}

/// The jumper number of each terminal key of `strip` that is on a jumper ([`chains`]).
pub fn jumper_numbers(prj: &Project, strip: &str) -> std::collections::BTreeMap<String, u32> {
    chains(prj, strip).into_iter().flat_map(|c| c.keys.into_iter().map(move |k| (k, c.number))).collect()
}

/// Puts terminal `key` (its designation, or `designation@level`; the first symbol in strip order
/// with it) on the jumper shown as `jumper` ([`chains`]), next to its neighbour in strip order on
/// it; 0 takes it off its jumper, whose terminals on either side are linked. A number no jumper
/// shows begins one on this terminal alone, which the next terminal set to that number joins.
pub fn set_jumper(prj: &mut Project, strip: &str, key: &str, jumper: u32) {
    let list = terminals(prj, strip);
    let Some(id) = list.iter().find(|t| t.key == key).map(|t| t.id) else { return };
    let before = chains(prj, strip);
    if jumper > 0 && before.iter().any(|c| c.number == jumper && c.ids.contains(&id)) {
        return;
    }
    // The jumper asked for, by its terminals, before this one leaves its own.
    let shown = before.iter().find(|c| c.number == jumper);
    let target: Vec<u64> = shown.map(|c| c.ids.iter().copied().filter(|t| *t != id).collect()).unwrap_or_default();
    let rank = |t: u64| list.iter().position(|x| x.id == t).unwrap_or(usize::MAX);
    let data = prj.strips.entry(strip.to_string()).or_default();
    crate::model::jumper_links::bridge(&mut data.links, &std::collections::BTreeSet::from([id]), rank);
    if jumper == 0 {
        return;
    }
    let kind = shown.map(|c| c.kind).unwrap_or_default();
    // A jumper begun on one terminal: shown as that number, else given it.
    let lone = match target.as_slice() {
        [one] => data.links.iter().position(|l| l.is_lone() && l.a.symbol == *one),
        [] if shown.is_none() => data.links.iter().position(|l| l.is_lone() && l.number == jumper),
        _ => None,
    };
    if let Some(i) = lone {
        let l = data.links.remove(i);
        data.links.push(JumperLink::new(l.a.symbol, id, l.kind));
        return;
    }
    // Between its neighbours on the jumper where they are linked with each other, else next to one.
    let at = rank(id);
    let prev = target.iter().copied().filter(|t| rank(*t) < at).max_by_key(|t| rank(*t));
    let next = target.iter().copied().filter(|t| rank(*t) > at).min_by_key(|t| rank(*t));
    match (prev, next) {
        (Some(p), Some(n)) if data.links.iter().any(|l| l.joins(p, n)) => {
            let i = data.links.iter().position(|l| l.joins(p, n)).unwrap_or_default();
            let kind = data.links.remove(i).kind;
            data.links.push(JumperLink::new(p, id, kind));
            data.links.push(JumperLink::new(id, n, kind));
        }
        (Some(t), _) | (None, Some(t)) => data.links.push(JumperLink::new(t, id, kind)),
        (None, None) => data.links.push(JumperLink::lone(id, kind, jumper)),
    }
}

/// Gives the jumper shown as `jumper` ([`chains`]), or begun on one terminal with that number, the
/// kind `kind` on all its links. Refused for a number no jumper has.
pub fn set_jumper_kind(prj: &mut Project, strip: &str, jumper: u32, kind: JumperKind) -> Result<(), String> {
    let links: Vec<usize> = match chains(prj, strip).into_iter().find(|c| c.number == jumper) {
        Some(c) => c.links,
        None => prj.strips.get(strip).map(|d| d.links.iter().enumerate().filter(|(_, l)| l.is_lone() && l.number == jumper).map(|(i, _)| i).collect()).unwrap_or_default(),
    };
    if links.is_empty() {
        return Err(tr_fmt!("No jumper {} on strip {}", jumper, strip));
    }
    if let Some(data) = prj.strips.get_mut(strip) {
        for i in links {
            data.links[i].kind = kind;
        }
    }
    Ok(())
}

/// Sets the level of terminal `t` as the terminal strip window, the properties and
/// `set_terminal` do. Where another terminal of the schematic shares its designation (a
/// multi-level block drawn as `3`, `3`, `3`), the level goes on the symbol of `t` alone, so
/// that each becomes a level of its own (#1047); a further placement of a terminal is no
/// terminal of its own and shares nothing. Else on all symbols of its key. An upper level
/// puts it on a block (see above): `1`, `1+`, `1-` with levels 1, 2, 3 form one.
pub fn set_level(prj: &mut Project, strip: &str, t: &Terminal, level: u8) -> Result<(), String> {
    if level > MAX_LEVEL {
        return Err(tr_fmt!("Not a terminal key: {} (the level after @ is 2 to 9)", format!("{}@{level}", t.label)));
    }
    let list = terminals(prj, strip);
    let shared = list.iter().any(|o| o.label == t.label && (o.page, o.sym) != (t.page, t.sym));
    if shared && list.iter().any(|o| (o.page, o.sym) == (t.page, t.sym)) {
        return set_symbol_level(prj, strip, t.page, t.sym, level);
    }
    set_key_level(prj, strip, &t.key, level)
}

/// One row of the terminal diagram / strip editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub terminal: Option<Terminal>,
    pub label: String,
    /// Level of a multi-level terminal (1 = bottom).
    pub level: u8,
    pub jumper: u32,
    pub external: String,
    pub internal: String,
    pub potential: String,
    pub location: String,
    pub function_text: String,
}

fn targets(prj: &Project, nl: &Netlist, net: Option<usize>, exclude: (usize, usize)) -> String {
    let Some(ni) = net else { return String::new() };
    let mut v: Vec<String> = nl.nets[ni].pins.iter().filter(|p| (p.page, p.sym) != exclude).map(|p| pin_designation(prj, *p)).collect();
    v.sort_by(|a, b| natural_cmp(a, b));
    v.dedup();
    v.join(", ")
}

/// Terminal diagram rows of a strip including spare terminals. `nl`: potentials,
/// `open`: terminal sides apart.
pub fn rows(prj: &Project, strip: &str, nl: &Netlist, open: &Netlist) -> Vec<Row> {
    let data = prj.strips.get(strip).cloned().unwrap_or_default();
    let numbers = jumper_numbers(prj, strip);
    let mut out = Vec::new();
    let mut max = 0u32;
    for t in terminals(prj, strip) {
        let s = &prj.pages[t.page].symbols[t.sym];
        max = max.max(t.label.parse().unwrap_or(0));
        // Every connection point of a side: a terminal can have two clamps on a side.
        let side = |bottom: bool| {
            let pins = prj.symbol(&s.sym).map_or(vec![usize::from(bottom)], |d| d.side_pins(bottom));
            let mut all: Vec<String> = Vec::new();
            for v in pins.iter().map(|&i| targets(prj, open, open.pin_net.get(&(s.id, i)).copied(), (t.page, t.sym))) {
                all.extend(v.split(", ").filter(|x| !x.is_empty() && !all.iter().any(|a| a == x)).map(str::to_string).collect::<Vec<_>>());
            }
            all.join(", ")
        };
        out.push(Row {
            level: t.level,
            label: t.label.clone(),
            jumper: numbers.get(&t.key).copied().unwrap_or(0),
            external: side(false),
            internal: side(true),
            potential: nl.pin_net.get(&(s.id, 0)).map(|&n| crate::potentials::name_at(prj, nl, n)).unwrap_or_default(),
            location: crate::frame::reference(prj, t.page, s.pos),
            function_text: crate::text::function_text(prj, t.page, s).replace('\n', " "),
            terminal: Some(t),
        });
    }
    for i in 1..=data.spares {
        out.push(Row {
            terminal: None,
            label: (max + i).to_string(),
            level: 1,
            jumper: 0,
            external: String::new(),
            internal: String::new(),
            potential: String::new(),
            location: String::new(),
            function_text: "spare".into(),
        });
    }
    out
}

/// Width of a terminal whose part has no mounting data (mm).
pub const TERMINAL_WIDTH: f32 = 5.2;
/// Widths of end brackets and end plates whose parts are unknown (mm).
pub const END_BRACKET_WIDTH: f32 = 9.0;
pub const END_PLATE_WIDTH: f32 = 1.5;

/// Symbol of protective earth terminals.
pub const PE_SYMBOL: &str = "term_pe";

/// A symbol of protective earth terminals: [`PE_SYMBOL`] or a symbol of a national set
/// drawn like it (the square PE terminal of the Swiss set).
pub fn is_pe_symbol(sym: &str) -> bool {
    crate::symbols::iec_equivalent(sym).unwrap_or(sym) == PE_SYMBOL
}

/// A protective earth terminal part (tech data `Terminal type: PE`).
pub fn is_pe_part(part: &Part) -> bool {
    part.data_value("Terminal type").is_some_and(|t| t.eq_ignore_ascii_case("PE"))
}

/// A part whose functions are all terminals.
pub fn is_terminal_part(part: &Part) -> bool {
    !part.functions.is_empty() && part.functions.iter().all(|f| f.kind == FnKind::Terminal)
}

/// Terminal parts of a strip in the order of its parts list (project parts first,
/// then the built-in catalog).
fn terminal_parts<'a>(prj: &'a Project, strip: &str) -> Vec<&'a Part> {
    let Some(data) = prj.devices.get(strip) else { return Vec::new() };
    data.parts
        .iter()
        .filter_map(|r| prj.parts.iter().chain(crate::parts::catalog()).find(|p| p.number == r.number))
        .filter(|p| is_terminal_part(p))
        .collect()
}

/// The part of a terminal: PE terminals take the strip's PE terminal part, all others
/// its first other terminal part; either falls back to the first terminal part.
pub fn terminal_part<'a>(prj: &'a Project, strip: &str, pe: bool) -> Option<&'a Part> {
    let parts = terminal_parts(prj, strip);
    parts.iter().find(|p| is_pe_part(p) == pe).or(parts.first()).copied()
}

fn part_by_number<'a>(prj: &'a Project, number: &str) -> Option<&'a Part> {
    prj.parts.iter().chain(crate::parts::catalog()).find(|p| p.number == number)
}

/// What sits on the rail at one place of a strip.
#[derive(Clone, Debug, PartialEq)]
pub enum ElementKind {
    /// A terminal of the schematic (designation).
    Terminal(String),
    /// A spare terminal (designation).
    Spare(String),
    /// Holds the strip on the rail, at both ends.
    EndBracket,
    /// Covers the open side of the last terminal of a kind.
    EndPlate,
}

/// One element of a terminal strip on the rail.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub kind: ElementKind,
    /// Part number; empty if the strip has no terminal part.
    pub part: String,
    /// Width along the rail (mm).
    pub width: f32,
    /// Further levels of a multi-level terminal block: (level, designation).
    pub levels: Vec<(u8, String)>,
    /// No terminal of the schematic on level 1 of the block, only on its upper levels
    /// (levels set on the symbols): the designation of `kind` names the block alone.
    pub bottom_free: bool,
}

impl Element {
    /// Designation on `level` of this block (level 1 is the element's own, unless it is
    /// [`Element::bottom_free`]).
    pub fn at_level(&self, level: u8) -> Option<&str> {
        match (&self.kind, level) {
            (_, 0 | 1) if self.bottom_free => None,
            (ElementKind::Terminal(l) | ElementKind::Spare(l), 0 | 1) => Some(l),
            _ => self.levels.iter().find(|(v, _)| *v == level).map(|(_, l)| l.as_str()),
        }
    }

    /// Designations of the terminals on all levels of the block.
    pub fn designations(&self) -> Vec<&str> {
        let own = match &self.kind {
            ElementKind::Terminal(_) if self.bottom_free => None,
            ElementKind::Terminal(l) | ElementKind::Spare(l) => Some(l.as_str()),
            _ => None,
        };
        own.into_iter().chain(self.levels.iter().map(|(_, l)| l.as_str())).collect()
    }
}

/// Levels of a terminal part (tech data `Levels: 3`, otherwise 1).
pub fn part_levels(part: &Part) -> u8 {
    part.tech_value("Levels").and_then(|v| v.trim().parse().ok()).unwrap_or(1).max(1)
}

/// Accessory element named by the tech data `key` of a terminal part (`End bracket`,
/// `End plate`).
fn accessory(prj: &Project, terminal_part: &str, key: &str, kind: ElementKind, default_width: f32) -> Option<Element> {
    let number = part_by_number(prj, terminal_part)?.tech_value(key)?.trim().to_string();
    let width = part_by_number(prj, &number).and_then(|p| p.size()).map(|s| s[0]).unwrap_or(default_width);
    Some(Element { kind, part: number, width, levels: Vec::new(), bottom_free: false })
}

/// Product group of end bracket parts.
pub const END_BRACKET_GROUP: &str = "End bracket";

/// The end bracket part in the parts list of a strip (product group `End bracket`).
pub fn strip_end_bracket<'a>(prj: &'a Project, strip: &str) -> Option<&'a Part> {
    let data = prj.devices.get(strip)?;
    data.parts.iter().filter_map(|r| part_by_number(prj, &r.number)).find(|p| p.subgroup.eq_ignore_ascii_case(END_BRACKET_GROUP))
}

/// The strip on the rail in order, each element with its part and width: an end
/// bracket, the terminals, the spare terminals, an end bracket. An end plate follows
/// the last terminal of each part (where the next terminal has another part, and at
/// the end). The accessory parts come from the tech data of the terminal parts
/// (`End bracket: …`, `End plate: …`), unless the strip has `manual_accessories`;
/// an end bracket part in the strip's parts list takes the place of the one in the
/// tech data. Reports, the bill of materials and the panel layout all work from this.
pub fn strip_layout(prj: &Project, strip: &str) -> Vec<Element> {
    let terminals = terminal_elements(prj, strip);
    if terminals.is_empty() || prj.strips.get(strip).is_some_and(|d| d.manual_accessories) {
        return terminals;
    }
    let own = strip_end_bracket(prj, strip)
        .map(|p| Element { kind: ElementKind::EndBracket, part: p.number.clone(), width: p.size().map(|s| s[0]).unwrap_or(END_BRACKET_WIDTH), levels: Vec::new(), bottom_free: false });
    let bracket = |part: &str| own.clone().or_else(|| accessory(prj, part, "End bracket", ElementKind::EndBracket, END_BRACKET_WIDTH));
    let mut out: Vec<Element> = bracket(&terminals[0].part).into_iter().collect();
    for (i, e) in terminals.iter().enumerate() {
        out.push(e.clone());
        if terminals.get(i + 1).is_none_or(|next| next.part != e.part) {
            out.extend(accessory(prj, &e.part, "End plate", ElementKind::EndPlate, END_PLATE_WIDTH));
        }
    }
    out.extend(bracket(&terminals[terminals.len() - 1].part));
    out
}

/// Length of a strip on the rail (mm): the widths of its [`strip_layout`].
pub fn strip_length(prj: &Project, strip: &str) -> f32 {
    strip_layout(prj, strip).iter().map(|e| e.width).sum()
}

/// Terminals and spare terminals of a strip with their parts. A terminal on an upper level
/// stands on the block its symbol names ([`SymbolInst::block`]) when that terminal is in the
/// strip; else it starts a block of its own without a terminal on level 1
/// ([`Element::bottom_free`]).
fn terminal_elements(prj: &Project, strip: &str) -> Vec<Element> {
    let element = |kind, pe, number:Option<&str>| {
        let part = number.and_then(|n|part_by_number(prj,n)).or_else(||terminal_part(prj, strip, pe));
        let width = part.and_then(|p| p.size()).map(|s| s[0]).unwrap_or(TERMINAL_WIDTH);
        Element { kind, part: part.map(|p| p.number.clone()).unwrap_or_default(), width, levels: Vec::new(), bottom_free: false }
    };
    let list = terminals(prj, strip);
    let on: Vec<Option<u64>> = (0..list.len()).map(|i| base_of(prj, &list, i)).collect();
    let mut out: Vec<Element> = Vec::new();
    // The terminal at the bottom of each block of `out`.
    let mut bases: Vec<u64> = Vec::new();
    let mut max = 0u32;
    for (t, _) in list.iter().zip(&on).filter(|(_, b)| b.is_none()) {
        let symbol = &prj.pages[t.page].symbols[t.sym];
        let pe = is_pe_symbol(&symbol.sym);
        max = max.max(t.label.parse().unwrap_or(0));
        let number = symbol.values.contains_key("function.part_number").then(|| symbol.selected_part_number(prj)).flatten();
        bases.push(t.id);
        if t.level > 1 {
            let mut block = element(ElementKind::Terminal(t.label.clone()), pe, number);
            block.levels.push((t.level, t.key.clone()));
            block.bottom_free = true;
            out.push(block);
            continue;
        }
        out.push(element(ElementKind::Terminal(t.key.clone()), pe, number));
    }
    for (t, b) in list.iter().zip(&on) {
        let Some(b) = *b else { continue };
        max = max.max(t.label.parse().unwrap_or(0));
        match bases.iter().position(|x| *x == b) {
            Some(i) => out[i].levels.push((t.level, t.key.clone())),
            // Blocks that name each other in a circle: each stands alone.
            None => {
                let mut block = element(ElementKind::Terminal(t.label.clone()), false, None);
                block.levels.push((t.level, t.key.clone()));
                block.bottom_free = true;
                bases.push(t.id);
                out.push(block);
            }
        }
    }
    let spares = prj.strips.get(strip).map(|d| d.spares).unwrap_or(0);
    for i in 1..=spares {
        out.push(element(ElementKind::Spare((max + i).to_string()), false,None));
    }
    out
}

/// Why a jumper cannot be fitted as planned.
#[derive(Clone, Debug, PartialEq)]
pub enum JumperProblem {
    /// The terminal part names no jumper parts (tech data `Jumper: …`).
    NoPart,
    /// It needs more poles than the longest jumper part has.
    TooShort { needed: u32, longest: u32 },
    /// An end plate or end bracket lies between its terminals.
    Blocked,
    /// It connects terminals of different parts.
    MixedParts,
    /// It includes a PE terminal.
    Pe,
    /// A plug-in or saddle jumper between terminals on different levels.
    DifferentLevels,
    /// A plug-in or saddle jumper, or a busbar, between the levels of one block: a level bridge.
    OneBlock,
    /// A level bridge between terminals of different blocks.
    TwoBlocks,
    /// The terminal part names no level bridges (tech data `Level jumper: …`).
    NoLevelPart,
    /// A busbar passes terminals it does not connect: it touches every terminal it lies on.
    Skips(Vec<String>),
}

/// A plug-in jumper of a strip: from the first to the last terminal with the same
/// jumper number.
#[derive(Clone, Debug, PartialEq)]
pub struct Jumper {
    pub number: u32,
    pub kind: JumperKind,
    /// Level the jumper bridges (1 for single-level terminals).
    pub level: u8,
    /// Jumper part; empty without a suitable one.
    pub part: String,
    /// Poles of the part (cut to the length of `span` if longer).
    pub poles: u32,
    /// Terminals the jumper spans, in strip order.
    pub span: Vec<String>,
    /// Terminals in the span that are not jumpered: their teeth are broken off.
    pub broken: Vec<String>,
    pub problem: Option<JumperProblem>,
    /// Length of a busbar (mm): the widths of the elements it lies on; 0 for other kinds.
    pub length: f32,
}

impl Jumper {
    /// `3 poles`, or `cut from 10 to 3 poles` for a longer part; wire jumpers: the
    /// number of wires.
    pub fn length_text(&self) -> String {
        if self.kind == JumperKind::Busbar {
            return tr_fmt!("{} mm", format!("{:.1}", self.length));
        }
        if self.kind == JumperKind::Wire {
            return tr_fmt!("{} wires", self.span.len().saturating_sub(1));
        }
        match self.span.len() as u32 {
            n if self.poles > n => tr_fmt!("cut from {} to {} poles", self.poles, n),
            n => tr_fmt!("{} poles", n),
        }
    }

    /// `break off at 2, 4`; empty if every terminal of the span is jumpered.
    pub fn broken_text(&self) -> String {
        if self.broken.is_empty() {
            String::new()
        } else {
            tr_fmt!("break off at {}", self.broken.join(", "))
        }
    }

    /// `terminals 1 – 3`.
    pub fn span_text(&self) -> String {
        tr_fmt!("terminals {} – {}", self.span.first().cloned().unwrap_or_default(), self.span.last().cloned().unwrap_or_default())
    }

    /// The problem as a sentence (project check, terminal strip window).
    pub fn problem_text(&self, strip: &str) -> Option<String> {
        let n = self.number;
        Some(match self.problem.as_ref()? {
            JumperProblem::Blocked => tr_fmt!("{}: jumper {} crosses an end plate or end bracket", strip, n),
            JumperProblem::MixedParts => tr_fmt!("{}: jumper {} connects terminals of different parts", strip, n),
            JumperProblem::Pe => tr_fmt!("{}: jumper {} includes a PE terminal", strip, n),
            JumperProblem::DifferentLevels => tr_fmt!("{}: jumper {} connects terminals on different levels; use a wire jumper", strip, n),
            JumperProblem::OneBlock => tr_fmt!("{}: jumper {} connects different levels of one block; use a level bridge", strip, n),
            JumperProblem::TwoBlocks => tr_fmt!("{}: level bridge {} connects terminals of different blocks; use a plug-in jumper from block to block", strip, n),
            JumperProblem::NoLevelPart => tr_fmt!("{}: no part for level bridge {} (tech data Level jumper of the terminal part)", strip, n),
            JumperProblem::Skips(terms) => tr_fmt!("{}: busbar {} passes terminals {} without them: a busbar touches every terminal it lies on (two busbars, or the terminals elsewhere)", strip, n, terms.join(", ")),
            JumperProblem::TooShort { needed, longest } => tr_fmt!("{}: jumper {} needs {} poles, the longest jumper part has {}", strip, n, needed, longest),
            JumperProblem::NoPart => tr_fmt!("{}: no jumper part for jumper {} (tech data Jumper of the terminal part)", strip, n),
        })
    }
}

impl ElementKind {
    /// Name for lists: the designation of terminals, the kind of accessories.
    pub fn title(&self) -> String {
        match self {
            ElementKind::Terminal(label) | ElementKind::Spare(label) => label.clone(),
            ElementKind::EndBracket => tr("End bracket").into(),
            ElementKind::EndPlate => tr("End plate").into(),
        }
    }
}

/// Name of a jumper kind.
pub fn jumper_kind_title(k: JumperKind) -> &'static str {
    k.title()
}

/// Name of what joins two terminals without a wire ([`crate::netlist::Connection::joint`]).
pub fn joint_title(code: &str) -> &'static str {
    JumperKind::from_code(code).map_or_else(|| tr("mounting rail"), JumperKind::title)
}

/// Poles of a jumper part (tech data `Poles: 3`).
fn poles(prj: &Project, number: &str) -> u32 {
    part_by_number(prj, number).and_then(|p| p.tech_value("Poles")).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

/// The jumpers of a strip with their parts: plug-in and saddle jumpers and level bridges take the
/// shortest jumper part of the terminal part (tech data `Jumper: …` / `Saddle jumper:
/// …` / `Level jumper: …`) that spans the group; wire jumpers need no part.
pub fn strip_jumpers(prj: &Project, strip: &str) -> Vec<Jumper> {
    let Some(data) = prj.strips.get(strip).filter(|d| !d.links.is_empty()) else { return Vec::new() };
    let layout = strip_layout(prj, strip);
    let list = terminals(prj, strip);
    let mut out = Vec::new();
    for chain in chains_of(&list, &data.links) {
        let (number, kind) = (chain.number, chain.kind);
        let group: Vec<&String> = chain.keys.iter().collect();
        let lv = |l: &str| list.iter().find(|t| t.key == l).map_or(1, |t| t.level);
        let level = group.first().map_or(1, |l| lv(l));
        let mixed_levels = group.iter().any(|l| lv(l) != level);
        let at: Vec<usize> = layout.iter().enumerate().filter(|(_, e)| e.designations().iter().any(|d| group.iter().any(|g| g.as_str() == *d))).map(|(i, _)| i).collect();
        let (Some(&lo), Some(&hi)) = (at.first(), at.last()) else { continue };
        if group.len() < 2 {
            continue;
        }
        let elements = &layout[lo..=hi];
        // Terminals on different levels: those of one block take a level bridge.
        let across = if at.len() == 1 { JumperProblem::OneBlock } else { JumperProblem::DifferentLevels };
        let span: Vec<String> = if kind == JumperKind::Level && at.len() == 1 {
            // A level bridge passes every level between its lowest and its highest.
            let levels: Vec<u8> = group.iter().map(|l| lv(l)).collect();
            let (low, high) = (levels.iter().min().copied().unwrap_or(1), levels.iter().max().copied().unwrap_or(1));
            (low..=high).filter_map(|l| elements[0].at_level(l).map(String::from)).collect()
        } else if kind == JumperKind::Wire || mixed_levels {
            elements.iter().flat_map(|e| e.designations()).filter(|d| group.iter().any(|g| g.as_str() == *d)).map(String::from).collect()
        } else {
            // A block without a terminal on level 1 still takes a tooth, named by the block.
            elements
                .iter()
                .filter_map(|e| match e.at_level(level) {
                    Some(d) => Some(d.to_string()),
                    None if level <= 1 && e.bottom_free => Some(e.kind.title()),
                    None => None,
                })
                .collect()
        };
        let broken: Vec<String> = if matches!(kind, JumperKind::Wire | JumperKind::Busbar) { Vec::new() } else { span.iter().filter(|l| !group.contains(l)).cloned().collect() };
        let first = &layout[lo].part;
        let pe = part_by_number(prj, first).is_some_and(is_pe_part);
        if kind == JumperKind::Wire {
            let problem = pe.then_some(JumperProblem::Pe);
            out.push(Jumper { number, kind, level, part: String::new(), poles: 0, span, broken, problem, length: 0.0 });
            continue;
        }
        if kind == JumperKind::Busbar {
            // A busbar touches every terminal it lies on: none in between may be left out.
            let skipped: Vec<String> = span.iter().filter(|l| !group.contains(l)).cloned().collect();
            let part = part_by_number(prj, first).and_then(|p| p.tech_value("Busbar")).map(|v| v.split(',').next().unwrap_or("").trim().to_string()).unwrap_or_default();
            let problem = if mixed_levels {
                Some(across)
            } else if !skipped.is_empty() {
                Some(JumperProblem::Skips(skipped))
            } else {
                None
            };
            let length = elements.iter().map(|e| e.width).sum();
            out.push(Jumper { number, kind, level, part, poles: 0, span, broken, problem, length });
            continue;
        }
        let key = match kind {
            JumperKind::Saddle => "Saddle jumper",
            JumperKind::Level => "Level jumper",
            _ => "Jumper",
        };
        let candidates: Vec<(String, u32)> = part_by_number(prj, first)
            .and_then(|p| p.tech_value(key))
            .map(|list| list.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).map(|n| (n.clone(), poles(prj, &n))).collect())
            .unwrap_or_default();
        let needed = span.len() as u32;
        let fitting = candidates.iter().filter(|c| c.1 >= needed).min_by_key(|c| c.1);
        let (part, poles) = fitting.cloned().unwrap_or_default();
        let problem = if kind == JumperKind::Level && at.len() > 1 {
            Some(JumperProblem::TwoBlocks)
        } else if kind != JumperKind::Level && mixed_levels {
            Some(across)
        } else if elements.iter().any(|e| matches!(e.kind, ElementKind::EndPlate | ElementKind::EndBracket)) {
            Some(JumperProblem::Blocked)
        } else if elements.iter().any(|e| e.part != *first) {
            Some(JumperProblem::MixedParts)
        } else if pe {
            Some(JumperProblem::Pe)
        } else if candidates.is_empty() {
            Some(if kind == JumperKind::Level { JumperProblem::NoLevelPart } else { JumperProblem::NoPart })
        } else if fitting.is_none() {
            Some(JumperProblem::TooShort { needed, longest: candidates.iter().map(|c| c.1).max().unwrap_or(0) })
        } else {
            None
        };
        // A jumper that cannot sit where it is drawn has no part, so that nothing orders one.
        let (part, poles) = if matches!(problem, Some(JumperProblem::DifferentLevels | JumperProblem::OneBlock | JumperProblem::TwoBlocks | JumperProblem::Blocked)) { Default::default() } else { (part, poles) };
        out.push(Jumper { number, kind, level, part, poles, span, broken, problem, length: 0.0 });
    }
    out
}

/// Multi-level blocks with more levels than their part has (tech data `Levels`), a level
/// missing between the lowest and the highest of a block (from level 1, unless no terminal
/// of the block is on it), two terminals on one level, a terminal on the block of one that is
/// not in the strip, and one that does not stand next to its block in strip order.
pub fn level_problems(prj: &Project, strip: &str) -> Vec<String> {
    let mut v = Vec::new();
    let layout = strip_layout(prj, strip);
    let list = terminals(prj, strip);
    for e in &layout {
        let ElementKind::Terminal(label) = &e.kind else { continue };
        let top = e.levels.iter().map(|(l, _)| *l).max().unwrap_or(1);
        let has = part_by_number(prj, &e.part).map_or(1, part_levels);
        if top > has {
            v.push(tr_fmt!("{}: terminal {} uses {} levels, its part {} has {}", strip, label, top, e.part, has));
        }
        let mut taken: Vec<u8> = if e.bottom_free { Vec::new() } else { vec![1] };
        for (l, _) in &e.levels {
            if taken.contains(l) {
                v.push(tr_fmt!("{}: block {} has two terminals on level {}", strip, label, l));
            }
            taken.push(*l);
        }
        let low = taken.iter().copied().min().unwrap_or(1);
        for l in (low + 1..top).filter(|l| !taken.contains(l)) {
            v.push(tr_fmt!("{}: block {} has no terminal on level {}", strip, label, l));
        }
    }
    for (i, t) in list.iter().enumerate() {
        let s = &prj.pages[t.page].symbols[t.sym];
        if s.level.is_some_and(|l| l > MAX_LEVEL) {
            v.push(tr_fmt!("{}: terminal {} has a level in the project file that is not 1 to 9; it counts as no level", strip, t.label));
        }
        if s.block != 0 && t.level > 1 && !list.iter().any(|o| o.id == s.block) {
            v.push(tr_fmt!("{}: terminal {} stands on the block of a terminal that is not in the strip", strip, t.key));
            continue;
        }
        let Some(base) = base_of(prj, &list, i) else { continue };
        let Some(b) = list.iter().position(|o| o.id == base) else { continue };
        // Between the terminal and its block only terminals of the same block.
        let (lo, hi) = (i.min(b), i.max(b));
        if (lo..=hi).any(|k| k != b && base_of(prj, &list, k) != Some(base)) {
            v.push(tr_fmt!("{}: terminal {} does not stand next to its block {}", strip, t.key, list[b].key));
        }
    }
    v
}

/// The board a strip belongs to for its mounting rail: the cabinet it is placed in, else
/// its tag without the last product aspect (`=HV+HWR-XPE` → `=HV+HWR`); a strip with
/// neither (`-X1`) is a board of its own, so that it shares its rail with no other strip.
fn rail_board(prj: &Project, strip: &str) -> String {
    match prj.layout.find_device(strip).map(|(ei, _)| &prj.layout.enclosures[ei]).filter(|e| !e.is_room()) {
        Some(e) => e.name.clone(),
        None => match strip.rfind('-').map(|i| &strip[..i]).filter(|b| !b.is_empty()) {
            Some(b) => b.to_string(),
            None => format!("\u{2}{strip}"),
        },
    }
}

/// The PE terminals connected by the mounting rail (strips with [`StripData::pe_rail`]),
/// board by board: (strip, terminal key) of each.
pub fn rail_groups(prj: &Project) -> Vec<Vec<(String, String)>> {
    let mut boards: std::collections::BTreeMap<String, Vec<(String, String)>> = std::collections::BTreeMap::new();
    for strip in prj.strips.iter().filter(|(_, d)| d.pe_rail).map(|(s, _)| s) {
        for t in terminals(prj, strip) {
            if is_pe_symbol(&prj.pages[t.page].symbols[t.sym].sym) {
                boards.entry(rail_board(prj, strip)).or_default().push((strip.clone(), t.key));
            }
        }
    }
    boards.into_values().filter(|g| g.len() > 1).collect()
}

/// The PE terminal `key` of `strip` lies on the mounting rail of its board.
pub fn on_rail(prj: &Project, strip: &str, key: &str) -> bool {
    prj.strips.get(strip).is_some_and(|d| d.pe_rail) && terminals(prj, strip).iter().any(|t| t.key == key && is_pe_symbol(&prj.pages[t.page].symbols[t.sym].sym))
}

/// The terminals each jumper of all strips joins ([`chains`]): (strip, terminal keys), the keys
/// on the pages, so that the netlist joins them as before.
pub fn jumper_groups(prj: &Project) -> Vec<(String, Vec<String>)> {
    jumper_joints(prj).into_iter().map(|(strip, _, keys)| (strip, keys)).collect()
}

/// [`jumper_groups`] with the kind of each jumper.
fn jumper_joints(prj: &Project) -> Vec<(String, JumperKind, Vec<String>)> {
    let linked: std::collections::HashSet<&str> = prj.strips.iter().filter(|(_, d)| !d.links.is_empty()).map(|(s, _)| s.as_str()).collect();
    if linked.is_empty() {
        return Vec::new();
    }
    // Run on every change of the project: the terminals of all these strips in one walk of the pages.
    let lists = terminals_where(prj, |tag| linked.contains(tag));
    let mut v = Vec::new();
    for (strip, data) in prj.strips.iter().filter(|(_, d)| !d.links.is_empty()) {
        let list = lists.get(strip.as_str()).map_or(&[][..], Vec::as_slice);
        v.extend(chains_of(list, &data.links).into_iter().filter(|c| c.keys.len() > 1).map(|c| (strip.clone(), c.kind, c.keys)));
    }
    v
}

/// What connects terminals with each other without a wire: the jumpers of the strips (but not
/// wire jumpers, which are wires) and the mounting rail of the PE terminals. The wiring sets no
/// wire between two terminals joined like this.
#[derive(Default)]
pub struct Joints {
    /// The joints each terminal (strip, key) is on, as indexes into `joints`.
    on: std::collections::HashMap<(String, String), Vec<usize>>,
    /// The code of each joint ([`JumperKind::code`], [`JumperKind::RAIL`]) and the group of
    /// joints that share terminals: all their terminals are connected.
    joints: Vec<(&'static str, usize)>,
}

impl Joints {
    pub fn new(prj: &Project) -> Joints {
        let mut out = Joints::default();
        for (strip, kind, keys) in jumper_joints(prj).into_iter().filter(|(_, kind, _)| *kind != JumperKind::Wire) {
            out.join(kind.code(), keys.into_iter().map(|k| (strip.clone(), k)));
        }
        for rail in rail_groups(prj) {
            out.join(JumperKind::RAIL, rail.into_iter());
        }
        out
    }

    fn join(&mut self, code: &'static str, terminals: impl Iterator<Item = (String, String)>) {
        let n = self.joints.len();
        self.joints.push((code, n));
        for t in terminals {
            let on = self.on.entry(t).or_default();
            let met = on.first().map(|&j| self.joints[j].1);
            on.push(n);
            // Two joints on one terminal connect the terminals of both.
            if let Some(met) = met {
                let own = self.joints[n].1;
                self.joints.iter_mut().filter(|j| j.1 == own).for_each(|j| j.1 = met);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.joints.is_empty()
    }

    fn of(&self, prj: &Project, p: PinRef) -> Option<&Vec<usize>> {
        let s = &prj.pages[p.page].symbols[p.sym];
        if self.is_empty() || !is_terminal(prj, s) {
            return None;
        }
        self.on.get(&(s.tag.clone(), prj.terminal_key(s)))
    }

    /// The terminals connected with the one of `p`, as a number they share.
    fn group(&self, prj: &Project, p: PinRef) -> Option<usize> {
        self.of(prj, p).and_then(|on| on.first()).map(|&j| self.joints[j].1)
    }

    /// The code of what connects the terminals of `a` and `b`: the joint both are on, else the
    /// first of `a` (two jumpers that meet at a terminal between them). `None`: not connected,
    /// or two points of one terminal.
    pub fn between(&self, prj: &Project, a: PinRef, b: PinRef) -> Option<&'static str> {
        let (on_a, on_b) = (self.of(prj, a)?, self.of(prj, b)?);
        let key = |p: PinRef| (&prj.pages[p.page].symbols[p.sym].tag, prj.terminal_key(&prj.pages[p.page].symbols[p.sym]));
        if key(a) == key(b) || self.group(prj, a) != self.group(prj, b) {
            return None;
        }
        on_a.iter().find(|j| on_b.contains(j)).or(on_a.first()).map(|&j| self.joints[j].0)
    }
}

/// The connection points a chain of wires has reached, those joined without a wire
/// ([`Joints`]) with each other from the start.
pub struct Reached {
    group: std::collections::HashMap<(usize, usize, usize), usize>,
}

impl Reached {
    pub fn new(prj: &Project, joints: &Joints, pairs: &[[PinRef; 2]]) -> Reached {
        let mut group = std::collections::HashMap::new();
        let mut first: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for p in pairs.iter().flatten() {
            let n = group.len();
            let own = joints.group(prj, *p).map_or(n, |g| *first.entry(g).or_insert(n));
            group.entry((p.page, p.sym, p.pin)).or_insert(own);
        }
        Reached { group }
    }

    /// Adds the wire `pair`; whether its ends were not connected yet.
    pub fn add(&mut self, pair: &[PinRef; 2]) -> bool {
        let [Some(a), Some(b)] = pair.map(|p| self.group.get(&(p.page, p.sym, p.pin)).copied()) else { return true };
        self.group.values_mut().filter(|g| **g == b).for_each(|g| *g = a);
        a != b
    }
}

/// The terminals a jumper joins to others, by page and symbol index: those with the keys of
/// [`jumper_groups`], found in the same one walk of the pages, so that no key is looked up per terminal.
pub fn jumpered_terminals(prj: &Project) -> std::collections::HashSet<(usize, usize)> {
    let linked: std::collections::HashSet<&str> = prj.strips.iter().filter(|(_, d)| !d.links.is_empty()).map(|(s, _)| s.as_str()).collect();
    let mut out = std::collections::HashSet::new();
    if linked.is_empty() {
        return out;
    }
    let lists = terminals_where(prj, |tag| linked.contains(tag));
    for (strip, data) in prj.strips.iter().filter(|(_, d)| !d.links.is_empty()) {
        let list = lists.get(strip.as_str()).map_or(&[][..], Vec::as_slice);
        let keys: std::collections::HashSet<String> = chains_of(list, &data.links).into_iter().filter(|c| c.keys.len() > 1).flat_map(|c| c.keys).collect();
        out.extend(list.iter().filter(|t| keys.contains(&t.key)).map(|t| (t.page, t.sym)));
    }
    out
}

/// What is wrong with a link of a jumper (plan 2.21, decision 8).
#[derive(Clone, Debug, PartialEq)]
pub enum LinkProblem {
    /// An end is no terminal of the strip (deleted, on another strip, or not analysed): the key of
    /// the end that is one, if one is.
    Loose { key: Option<String>, ids: Vec<u64> },
    /// The links of a jumper run in a circle.
    Cycle { number: u32, ids: Vec<u64> },
    /// A terminal does not take the kind of its jumper (the attribute `jumper_kinds` of its point).
    Refused { key: String, kind: JumperKind, id: u64 },
}

/// The kinds of jumper connection point `point` of `s` takes (attribute `jumper_kinds`): those set
/// on it, for point 0 (the terminal as a whole) those of all its points; empty: any.
fn accepted_kinds(prj: &Project, s: &SymbolInst, point: u32) -> Vec<String> {
    let Some(def) = prj.symbol(&s.sym) else { return Vec::new() };
    let pins: Vec<usize> = match point {
        0 => (0..def.pins.len()).collect(),
        p => s.pin_of_point(p).into_iter().collect(),
    };
    pins.iter().filter_map(|&pin| s.point_value(&def, pin, "jumper_kinds")).flat_map(|v| v.split(',').map(|w| w.trim().to_ascii_lowercase()).filter(|w| !w.is_empty()).collect::<Vec<_>>()).collect()
}

/// The links of `strip` with an end that is no terminal of it, the jumpers whose links run in a
/// circle and the terminals that do not take the kind of their jumper.
pub fn link_problems(prj: &Project, strip: &str) -> Vec<LinkProblem> {
    let Some(data) = prj.strips.get(strip).filter(|d| !d.links.is_empty()) else { return Vec::new() };
    let list = terminals(prj, strip);
    let find = |id: u64| list.iter().find(|t| t.id == id);
    // An end parked in a model option is away for now, not loose.
    let parked = crate::model::jumper_links::parked_ids(prj);
    let loose = |id: u64| find(id).is_none() && !parked.contains(&id);
    let mut out = Vec::new();
    for l in &data.links {
        let (a, b) = (find(l.a.symbol), find(l.b.symbol));
        if loose(l.a.symbol) || loose(l.b.symbol) {
            out.push(LinkProblem::Loose { key: a.or(b).map(|t| t.key.clone()), ids: [l.a.symbol, l.b.symbol].into_iter().filter(|id| find(*id).is_some()).collect() });
        }
    }
    for c in chains_of(&list, &data.links) {
        // A tree of n terminals has n-1 links: one more closes a circle.
        let links = c.links.iter().filter(|&&i| !data.links[i].is_lone()).count();
        if links >= c.ids.len() && c.ids.len() > 1 {
            out.push(LinkProblem::Cycle { number: c.number, ids: c.ids.clone() });
        }
        for &i in &c.links {
            let l = &data.links[i];
            for end in [l.a, l.b] {
                let Some(t) = find(end.symbol) else { continue };
                let kinds = accepted_kinds(prj, &prj.pages[t.page].symbols[t.sym], end.point);
                let refused = LinkProblem::Refused { key: t.key.clone(), kind: l.kind, id: t.id };
                if !kinds.is_empty() && !kinds.iter().any(|k| k == l.kind.code()) && !out.contains(&refused) {
                    out.push(refused);
                }
            }
        }
    }
    out
}

/// A device is a terminal strip: it has terminals and no main function.
pub fn is_strip(prj: &Project, tag: &str) -> bool {
    let funcs = || prj.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == tag).filter_map(|s| prj.symbol(&s.sym).map(|d| (s.func(&d), s.box_role)));
    !funcs().any(|(f, role)| matches!(f, Func::Main { .. }) && role == DeviceBoxRole::Device) && funcs().any(|(f, _)| matches!(f, Func::Terminal))
}

/// Terminals of `number` placed one by one in the panel layout that the strip layout does not draw.
fn undrawn_panel_terminals(prj: &Project, tag: &str, number: &str, layout: &[Element]) -> usize {
    // A terminal placed by hand is named by its block, also one without a terminal on level 1.
    let blocks = layout.iter().filter_map(|e| match &e.kind {
        ElementKind::Terminal(l) | ElementKind::Spare(l) => Some(l.as_str()),
        _ => None,
    });
    let drawn: std::collections::BTreeSet<_> = layout.iter().flat_map(|e| e.designations()).chain(blocks).collect();
    prj.layout.enclosures.iter().flat_map(|e| &e.items)
        .filter(|i| i.kind == crate::model::panel::ItemKind::Device && i.tag == tag && i.part == number && !i.terminal.is_empty() && !drawn.contains(i.terminal.as_str()))
        .map(|i| i.terminal.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// The parts a device is made of and how many of each, as the bill of materials counts
/// them: a terminal strip (`strip`, see [`is_strip`]) its terminal parts as often as its
/// layout uses them, its end brackets, end plates and jumpers (busbars in metres), other
/// devices each part once, times its count. `physical` names the parts an item or an
/// enclosure stands for already (left out unless the count is for the whole device).
pub fn device_parts(prj: &Project, tag: &str, strip: bool, physical: &dyn Fn(&str) -> bool) -> Vec<(String, f32)> {
    device_part_rows(prj, tag, strip, physical).into_iter().map(|(_, part, qty)| (part, qty)).collect()
}

/// [`device_parts`] with the id of the part reference each comes from, 0 for the end brackets,
/// end plates and jumpers of a terminal strip.
pub fn device_part_rows(prj: &Project, tag: &str, strip: bool, physical: &dyn Fn(&str) -> bool) -> Vec<(u64, String, f32)> {
    let Some(data) = prj.devices.get(tag) else { return Vec::new() };
    let mut out: Vec<(u64, String, f32)> = Vec::new();
    let layout = if strip { strip_layout(prj, tag) } else { Vec::new() };
    let jumpers = if strip { strip_jumpers(prj, tag) } else { Vec::new() };
    let mut accessories: Vec<&str> = layout.iter().filter(|e| matches!(e.kind, ElementKind::EndBracket | ElementKind::EndPlate)).map(|e| e.part.as_str()).collect();
    accessories.extend(jumpers.iter().filter(|j| !j.part.is_empty() && j.kind != JumperKind::Busbar).map(|j| j.part.as_str()));
    for j in jumpers.iter().filter(|j| !j.part.is_empty() && j.kind == JumperKind::Busbar) {
        out.push((0, j.part.clone(), j.length / 1000.0));
    }
    out.extend(accessories.iter().map(|p| (0, p.to_string(), 1.0)));
    for r in data.parts.iter().filter(|r| r.quantity() > 0 && (r.total || !accessories.contains(&r.number.as_str()))) {
        if !r.total && physical(&r.number) {
            continue;
        }
        // Terminal parts as often as the strip layout uses them (PE terminals their own part), other parts once.
        let used = layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_) | ElementKind::Spare(_)) && e.part == r.number).count() + undrawn_panel_terminals(prj, tag, &r.number, &layout);
        let terminal_part = !layout.is_empty() && part_by_number(prj, &r.number).is_some_and(is_terminal_part);
        let per_device = if r.total { 1 } else if used > 0 || terminal_part { used } else { 1 };
        if per_device > 0 {
            out.push((r.id, r.number.clone(), (per_device * r.quantity() as usize) as f32));
        }
    }
    out
}
