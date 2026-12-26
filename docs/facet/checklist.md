# Checklist

Every "no" is a defect, or a decision to tell the user about. Start with the list at the end of [look.md](look.md).

**Library**
- [ ] Ready parts are used wherever one exists; no copy of a part lives inside a package.
- [ ] A missing part was named to the user, with an API for it if others could use it.
- [ ] No colour, font size, radius or duration is written by hand. An exception says why on its line: `// own: reason`.
- [ ] A part changed in `Kvarts.Controls` still matches its pair in `kit.slint`, and old properties still work.

**Look**
- [ ] States follow the table in look.md, focus and "not available" included.
- [ ] Chosen, current and on are three different looks.
- [ ] Nothing in the interface is written in Chinese or Japanese characters as an ornament.
- [ ] Counters, graphs and captions show real data.

**Check it in**
- [ ] the default theme, the theme "Charcoal", and light colours (there is no built-in light theme yet);
- [ ] cut and round corners, radius 0 and the largest;
- [ ] Russian and English; the longest and the empty content;
- [ ] the smallest allowed size;
- [ ] software rendering, for what runs in `kvarts-slot@aux` (notifications, clipboard, files, the password window).

**Behaviour** ([behavior.md](behavior.md))
- [ ] What can be taken back is done at once with Undo; only what cannot be taken back asks, with the focus on Cancel.
- [ ] Every press is answered at once; long work names itself, and a failure says what to do.
- [ ] Everything works without the pointer, and every control has a name for a screen reader.
- [ ] What is pressed answers on 28 px, never on less than 20. No state is told by colour alone.
- [ ] The empty, loading, failed and very long cases were looked at.
- [ ] A rare setting is folded under a named row; the default needs no change.
- [ ] Tab, arrows, Return and Escape do what [layout.md](layout.md) says.
- [ ] Animations off: everything still works, at once.
- [ ] Hidden or idle: no polling and no redraws.
- [ ] Settings come from a manifest; no key was renamed or lost.

**Words**
- [ ] [copy.md](copy.md) holds, and the Russian translation is complete.

Test in `scripts/kvarts-dev` or `scripts/kvarts-sandbox`, never with a nested window manager outside them.
