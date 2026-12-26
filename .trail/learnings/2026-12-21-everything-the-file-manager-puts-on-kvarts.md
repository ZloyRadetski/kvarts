---
title: "Everything the file manager puts on disk goes through one copy and one placing module, and originals go last"
author: Kvarts
date: 2026-12-21
branch: architecture
cost: { minutes: 31, tokens: 374147 }
id: l-0ee891c8
scope: repo
status: active
src: agent
touches:
  - crates/kvarts-ui/ui/kit.slint
---

## Decided
Copying, moving, Undo, Trash and unpacking share one set of rules: a name is never taken over by accident, a new file is written aside and swapped in when complete, and on a move to another disk the originals are removed only after everything is copied and flushed. "Overwrite" on two folders joins them; a file and a folder never replace each other. "Apply to all" is remembered separately for folders and files, so joining all folders does not silently replace all files. Archives are unpacked aside and then placed like any move, which is how "Extract here" asks about same names.
In the code: `crates/kvarts-filed/src/copy.rs` (primitives), `place.rs` (`Placer`, `Watch`), `trash.rs` (per-disk trash).
Only two things are asked about first: ending a whole tree, and ending a process the session or system stands on. Plain "End task" and "Force quit" stay immediate, because a question on every use gets clicked through. What has not closed after 3 seconds is offered for forcing; that question opens by itself, so Enter does not agree to it.
Every signal goes to a process identified by pid and start time through a pidfd, since the list can be paused for minutes and a password takes time to type, and pids are reused.
Other users' processes: the normal password window shows the exact `kill` command, so there is no second question of ours.
In the code: `crates/kvarts-taskmgr/src/end.rs` (`VITAL`), `actions.rs` (`Target`, `signal`), `crates/kvarts-config/src/admin.rs` (shared runner), `Ask` in `crates/kvarts-ui/ui/kit.slint` (shared question).

## Tried and ruled out
Removing the old target before copying, and bare `rename(2)` in Undo: both lost files.
Attaching a disk image with udisksctl from Claude to test the per-disk trash: it needs a password.
Giving `kvarts-authd` the privileged work, as first planned: it is only the password agent and runs as the user, so it would have needed a new root helper of our own.

## Watch out
A copy that replaced a file is not offered for Undo on purpose: undoing it would leave neither version.
The per-disk trash was not tried on a real second disk; the test for it is ignored by default and needs `KVARTS_TEST_DISK` and `XDG_DATA_HOME`.
Phones and other GVfs mounts cannot rename, so there the file is written directly and a replacement is not safe against interruption.
`kill pid:number` (the pid reuse check) needs a recent util-linux; 2.42 has it.
A message passed to `tr()` through a variable is invisible to the string collector and silently loses its translation; write the text inside `tr("...")`.
The real password path was not run: a request from the nested session could open the password window on the user's real screen. It was checked with a stand-in pkexec.
