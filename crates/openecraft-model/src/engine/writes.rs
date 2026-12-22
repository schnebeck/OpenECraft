//! Who wrote what (roadmap 2.40, AG-23 in `docs/architecture/operations.md`): the writes of every
//! client not undone since the last rebase or replace, per target in their order. A step of a client
//! cannot be undone when another client wrote a property it wrote later: undo would take back the
//! other's change too. Kept in memory; a reopened folder seeds it from its history (roadmap 3.15,
//! [`super::resume`]), whose writes name their author and time ([`Who`]).

use std::collections::HashMap;
use std::fmt;

use openecraft_i18n::tr_fmt;

use crate::model::Project;

use super::object::{PropRef, TypedOp};
use super::op::Op;
use super::resume::{Who, ELSEWHERE};
use super::txn::{ClientId, Txn};

/// What an operation writes, as far as undo goes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A page or an object on a page, by its hidden id.
    Object(u64),
    /// The device row and the id of a tag.
    Device(String),
    /// A hidden id of a device (renamed or given to a tag).
    DeviceId(u64),
    /// The parts of the project (rows move when one is inserted).
    Parts,
    /// A top-level field of the project.
    Field(&'static str),
    /// A row of the structure segments.
    Segment(u64),
    /// A foreign ID of a system.
    ForeignKey(String, String),
    /// A counter of the numbering of a scope.
    Counter(String, String),
}

/// A write of one property of a target, or of the target as a whole (`prop` is `None`), which
/// meets every property of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    pub target: Target,
    pub prop: Option<PropRef>,
}

/// A write of another client that keeps a step from being undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub target: Target,
    pub prop: Option<PropRef>,
    pub by: ClientId,
    /// Who wrote and when, for a write of an earlier session (the latest one of `by`); none in the session.
    pub who: Option<Who>,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.target {
            Target::Object(id) | Target::DeviceId(id) | Target::Segment(id) => write!(f, "#{id}")?,
            Target::Device(tag) => write!(f, "{tag}")?,
            Target::Parts => write!(f, "parts")?,
            Target::Field(name) => write!(f, "{name}")?,
            Target::ForeignKey(a, b) | Target::Counter(a, b) => write!(f, "{a} {b}")?,
        }
        match self.prop {
            Some(p) => write!(f, " {p:?}"),
            None => Ok(()),
        }
    }
}

/// What `op` writes.
pub fn writes(op: &Op) -> Vec<Write> {
    let Op::Typed(op) = op else { return Vec::new() };
    let whole = |target| Write { target, prop: None };
    match op {
        TypedOp::Create { object, .. } | TypedOp::Delete { object, .. } => vec![whole(Target::Object(object.id()))],
        TypedOp::SetProp { object, prop, .. } => vec![Write { target: Target::Object(*object), prop: Some(*prop) }],
        TypedOp::Update { object, .. } | TypedOp::Move { object, .. } | TypedOp::Reorder { object, .. } => vec![whole(Target::Object(*object))],
        TypedOp::Device { tag, .. } => vec![whole(Target::Device(tag.clone()))],
        TypedOp::DeviceId { tag, before, after } => {
            std::iter::once(whole(Target::Device(tag.clone()))).chain([before, after].into_iter().flatten().map(|id| whole(Target::DeviceId(*id)))).collect()
        }
        TypedOp::RenameDevice { id, before, after } => vec![whole(Target::DeviceId(*id)), whole(Target::Device(before.clone())), whole(Target::Device(after.clone()))],
        TypedOp::PartRow { .. } => vec![whole(Target::Parts)],
        TypedOp::SetField { after, .. } => vec![whole(Target::Field(after.name()))],
        TypedOp::RenameSegment { id, .. } => vec![whole(Target::Segment(*id))],
        TypedOp::ForeignKey { system, foreign, .. } => vec![whole(Target::ForeignKey(system.clone(), foreign.clone()))],
        TypedOp::Allocate { group, scope, .. } => vec![whole(Target::Counter(group.clone(), scope.clone()))],
    }
}

fn txn_writes(txn: &Txn) -> impl Iterator<Item = Write> + '_ {
    txn.ops.iter().flat_map(writes)
}

/// Whether two writes of one target meet: one of them writes it whole, or both the same property.
fn meets(a: Option<PropRef>, b: Option<PropRef>) -> bool {
    a.is_none() || b.is_none() || a == b
}

/// A write noted: its client, property, number and where in `Writers::whos` its author is.
type Noted = (ClientId, Option<PropRef>, u64, Option<u32>);

/// The writes not undone, per target, oldest first, each with its number. Those of the first client
/// are noted only from the first write of a second one on: the ones before lie under every write of the
/// others, which is what a write that is not noted stands for ([`Writers::conflicts`]), so a session of
/// one client keeps none.
#[derive(Clone, Debug, Default)]
pub struct Writers {
    first: Option<ClientId>,
    /// A second client wrote.
    shared: bool,
    by: HashMap<Target, Vec<Noted>>,
    /// The number of the last write ([`Writers::mark`]).
    n: u64,
    /// Who made the steps of earlier sessions ([`Writers::record_by`]).
    whos: Vec<Who>,
}

impl Writers {
    /// Notes the writes of an applied (or redone) step.
    pub fn record(&mut self, txn: &Txn) {
        self.record_by(txn, None);
    }

    /// [`Writers::record`] of a step of an earlier session, made by `who`.
    pub fn record_by(&mut self, txn: &Txn, who: Option<Who>) {
        self.shared |= *self.first.get_or_insert(txn.client) != txn.client;
        if !self.shared {
            return;
        }
        let at = who.map(|who| {
            self.whos.push(who);
            u32::try_from(self.whos.len() - 1).unwrap_or(u32::MAX)
        });
        for w in txn_writes(txn) {
            self.n += 1;
            self.by.entry(w.target).or_default().push((txn.client, w.prop, self.n, at));
        }
    }

    /// Forgets the writes of an undone step: the last of each by its client, so that the writer
    /// before it is the last one again.
    pub fn take_back(&mut self, txn: &Txn) {
        for w in txn_writes(txn) {
            let Some(list) = self.by.get_mut(&w.target) else { continue };
            if let Some(i) = list.iter().rposition(|e| (e.0, e.1) == (txn.client, w.prop)) {
                list.remove(i);
            }
            if list.is_empty() {
                self.by.remove(&w.target);
            }
        }
    }

    /// The writes of other clients after those of `txn` that meet them: empty when undoing `txn`
    /// takes back nothing of theirs. A write of `txn` that is not noted (it came before a rebase or the second client)
    /// counts every write of the others.
    pub fn conflicts(&self, txn: &Txn) -> Vec<Conflict> {
        self.find(txn.client, txn_writes(txn), None)
    }

    /// [`Writers::conflicts`] of one op of a step of `client`: the op is unchanged by the others
    /// when it is empty (what "undo the rest" takes back).
    pub fn op_conflicts(&self, client: ClientId, op: &Op) -> Vec<Conflict> {
        self.find(client, writes(op).into_iter(), None)
    }

    /// The writes of other clients after the mark `since` that meet those of `txn`: empty when
    /// redoing `txn`, undone at that mark, overwrites nothing of theirs.
    pub fn redo_conflicts(&self, txn: &Txn, since: u64) -> Vec<Conflict> {
        self.find(txn.client, txn_writes(txn), Some(since))
    }

    /// The number of the last write noted: what came after it is newer.
    pub fn mark(&self) -> u64 {
        self.n
    }

    fn find(&self, client: ClientId, writes: impl Iterator<Item = Write>, since: Option<u64>) -> Vec<Conflict> {
        let mut out: Vec<Conflict> = Vec::new();
        for w in writes {
            let Some(list) = self.by.get(&w.target) else { continue };
            let from = match since {
                Some(since) => list.partition_point(|e| e.2 <= since),
                None => list.iter().rposition(|e| (e.0, e.1) == (client, w.prop)).map_or(0, |i| i + 1),
            };
            for &(by, prop, _, at) in &list[from..] {
                if by == client || !meets(w.prop, prop) {
                    continue;
                }
                let who = at.and_then(|i| self.whos.get(i as usize)).cloned();
                let c = Conflict { target: w.target.clone(), prop: prop.or(w.prop), by, who };
                match out.iter_mut().find(|o| (&o.target, o.prop, o.by) == (&c.target, c.prop, c.by)) {
                    // The latest write of a client names it.
                    Some(o) => o.who = c.who,
                    None => out.push(c),
                }
            }
        }
        out
    }

    /// Forgets every write: a rebase, across which only the steps of `first` stay, or a replace of the
    /// project (`None`), across which no step stays.
    /// The numbers go on, so that the marks of the redo steps that stay keep their meaning.
    pub fn clear(&mut self, first: Option<ClientId>) {
        *self = Writers { first, n: self.n, ..Writers::default() };
    }
}

/// The notice of an undo refused for `conflicts`, naming who changed what (by the client table
/// of `prj` where it knows the client).
pub fn notice(conflicts: &[Conflict], prj: &Project) -> String {
    use openecraft_base::error_kind::{coded, ErrorKind};
    let (who, what) = names(conflicts, prj);
    coded(ErrorKind::Locked, tr_fmt!("Not undone: {} changed {} since this step", who, what))
}

/// Who wrote and what, each as a list.
fn names(conflicts: &[Conflict], prj: &Project) -> (String, String) {
    let mut who: Vec<String> = Vec::new();
    for c in conflicts {
        let number = c.by.0 % ELSEWHERE;
        let client = || u16::try_from(number).ok().and_then(|n| prj.clients.get(n)).map(|cl| cl.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| number.to_string());
        let name = match &c.who {
            Some(w) if !w.author.is_empty() => w.author.clone(),
            _ => client(),
        };
        let time = c.who.as_ref().and_then(|w| Some((w.time.get(..10)?, w.time.get(11..16)?)));
        let name = match time {
            Some((day, at)) => format!("{name} ({day} {at} UTC)"),
            None => name,
        };
        if !who.contains(&name) {
            who.push(name);
        }
    }
    let what = conflicts.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
    (who.join(", "), what)
}

/// The notice of a redo refused for `conflicts`: written by others since the undo.
pub fn redo_notice(conflicts: &[Conflict], prj: &Project) -> String {
    use openecraft_base::error_kind::{coded, ErrorKind};
    let (who, what) = names(conflicts, prj);
    coded(ErrorKind::Locked, tr_fmt!("Not redone: {} changed {} since the undo", who, what))
}

#[cfg(test)]
mod tests;
