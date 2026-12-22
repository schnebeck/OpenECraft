# Revisions, review and change management

Revisions with locked pages and marked changes, the approval workflow, checkpoints with compare and merge, comments and redlining, and change requests.

## Revisions

A revision stores a snapshot of all pages and can release (lock) them;
locked pages are read only. Changes since the last released revision (added / changed /
removed symbols, wires, texts, graphics, dimensions, images, connection and cable
definitions, T-junctions, regions, pages and their properties) are listed, marked on the pages with a revision
triangle and reported in the *revision overview*; changed items name the changed
properties with old and new value (`Device tag: -K1 › -K2; Position`).

The command `revision_changes` (command line, MCP, the Plugins tab) lists the changes since
any revision or checkpoint, chosen by its name, not only since the last released revision: the
changed items of each page and, for a revision that keeps the whole project (released by this
version or a later one) and a checkpoint, the changed devices, terminal strips, plugs, cables,
parts and settings, compared with that project.

The *Revisions* pane chooses how the changes are marked: *Revision style* picks one of the
project's revision styles (*Built-in style*: the revision triangle alone) and *Marks since* the
revision the changes are marked since, from the list of revisions (*Last released revision* by
default). The pages on screen, the revision overview and every export follow the choice; the
command `set_revision_marking` sets both on the command line and in MCP. An export can mark the
changes otherwise without changing the project: the PDF, SVG, HTML, DXF and DWG exports take a
*Revision style* and a *Marks since* of their own (parameters `style` and `since`; *As in the
project* by default).

*Revision markers* in the same pane set the look of the triangle with the revision index:
*Show* hides it everywhere (also where the revision style puts one), *Own colour* gives it a
colour of its own instead of the one of the style's marks, and *Size* its height (3.8 mm unless
changed, 1.5 to 20 mm); the pages, the overview and the exports follow, and
`set_revision_marking` takes the same as `marker`, `marker_color` and `marker_size`. Every row of
the list of revisions has *Edit date, author and description*, which corrects them also for a
released revision (its index and the pages it keeps stay), and *Delete revision*, which removes
a draft as well as a released revision after asking: the pages a released one kept are lost,
the project's revision goes back to the last released one left and the changes are marked since
it. The commands are `edit_revision` and `delete_revision`.

A change that would edit released pages (renaming a device or cable, an identifier of the
structure, a cell of a table, a symbol on a page, the letter codes) is not just refused: the
editor says which pages are released and offers to start the next revision. Yes keeps what the
released pages look like (a page locked without a revision gets its snapshot first), starts the
next revision as a draft, unlocks only the pages named and makes the change, all as one undo
step; release the revision again when you are done. Pages that a subproject holds are locked
for another reason and are never unlocked this way. On the command line and in MCP every command
that changes the project takes the parameter `start_revision` for that yes; without it the
refusal names the pages and the parameter.

## Release workflow

With approvers defined (*Project data › Revisions… › Approval
workflow*: user names and the number of approvals needed) a new revision starts as a
draft, is submitted for review, approved or rejected by the approvers (recorded with
user, date and note) and released once approved. Pages changed in any way after the
submission block the release until the revision is submitted again (earlier approvals
become void).

## Checkpoints and compare / merge

A released revision keeps the whole project as it was at its release (pages, devices, parts,
cables, panel layout, settings). A checkpoint keeps it too without releasing anything: it is
listed with the revisions, but locks no pages and takes no revision index.
*Project data › Compare and checkpoints…* creates and deletes checkpoints and compares the
project with a revision, a checkpoint or another project file: added / removed / changed pages
(with the changed items), devices, parts, potentials, cables, harnesses, enclosures, terminal
strips, plugs, PLC cards and settings sections. Selected differences are taken over. A project
of an earlier version converts as it is opened: the baseline a release stored becomes the
project of its revision, a baseline saved by hand a checkpoint. On the command line and in MCP
the command `checkpoint` creates a checkpoint and, with `discard`, removes it.

The commands `compare_projects` and `verify_incoming` (command line, MCP, the Plugins tab;
the parameter `revision` names a revision or checkpoint, `baseline` is its former name) list
the changes object by object, by the id of each object: added, removed, changed and
moved, with every changed property and its old and new value; a renamed device is changed,
not removed and added. `verify_incoming` verifies an incoming project against a reference
(a revision, a checkpoint or another project) without changing either: its changes, the data check, the
check findings the reference does not have and the violated planning rules.

## Review: comments and redlining

Comments on a page position with status (open, in
progress, resolved, rejected), author, date and replies; redline (to be changed) and
greenline (changed as built) markup as line, rectangle, revision cloud or text. They are
drawn on a layer of their own (shown on screen, not in exports), listed in the *Review*
tab of the navigator and can be added to released pages and to pages another user has
locked. On the project server they are merged record by record without locks.
**PDF comments** a reviewer made in a PDF export (Acrobat or another viewer: notes,
text boxes, highlights, shapes, replies) are imported into the review layer
(*Review › Import PDF comments…*, command `import_pdf_comments`); rectangles and
lines also become redline markup, comments imported before are skipped.

The name on comments, replies, markups, approvals and new revisions, which is also the
name checked against the approvers, is a name the project server knows (the user of the
open shared project, also while the sign-in has expired, the caller a
server behind Cloudflare Access names, the signed-in user, a user name typed for the
server); without one it is the name of *Settings › General* (also the creator of a new
project), else the account name of this computer or the project's creator. Setting a
name there changes the name approvals are checked with.

## Change requests

Requests from inside or outside the project (number, title,
description, requester, origin, priority, status, affected pages and devices,
implementing revision) with linked comments (*Project data › Change requests…*). Exchange
with other systems as CSV (`Number;Title;Description;Requester;Origin;Date;Priority;
Status;Pages;Devices;Revision`) or JSON; importing updates requests with a known number.
