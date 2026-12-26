---
title: "Lithic decides how a thing looks and Apple's principles decide how it behaves; buttons show ordinary letters"
author: Kvarts
date: 2026-12-26
cost: { minutes: 22, tokens: 110079 }
id: l-2f0a2b86
scope: repo
status: active
src: agent
touches:
  - CLAUDE.md
  - crates/kvarts-ui/ui/kit.slint
  - docs/HIG.md
  - docs/STYLE.md
  - docs/lithic/README.md
  - docs/lithic/behavior.md
  - docs/lithic/checklist.md
  - docs/lithic/copy.md
  - docs/lithic/look.md
  - qt/style/kvarts-style.cpp
---

## Decided
The user asked for Apple's design principles beside the Lithic ones and approved this split: Lithic decides the look, Apple's guidelines decide the behaviour, and where the look makes a thing hard to read, understand or press, the look gives way. Lithic keeps depth by lines and tone, and the 45 degree corners. Buttons moved from tracked capitals to ordinary semibold letters because words are easier to read that way; capitals stay for small service labels. Section numbering stays in Settings only.
Apple's advice to keep settings few is deliberately not followed: customization is the first principle of the project. Good defaults and folding rare settings are taken from it instead.

## Tried and ruled out
Making pressed areas bigger: not needed for the usual controls, they already have Apple's macOS sizes (28 usual, 20 least).

## Watch out
Apple's pages that were read have no rule against capitals. Ordinary letters on buttons are our own decision, do not quote Apple for it.
A button is drawn in three places that must change together: QML, Slint and the Qt style.
The file manager and the task manager have not been gone through by these rules yet; the tabs of the task manager still use capitals.
In the code: docs/lithic/behavior.md; TextButton.qml (`asWritten` does nothing now), `Btn` in kit.slint, the dialog buttons in qt/style/kvarts-style.cpp.
