# Behaviour

[design.md](design.md) says how Kvarts looks. This page says how it behaves, after the design principles of Apple's Human
Interface Guidelines.

**The rule between the two: Facet decides how a thing looks, this page decides how it acts. Where the look makes a thing
hard to read, to understand or to press, the look gives way.** Above both stand the principles of the project:
customization, security and speed.

## Principles

The names are Apple's; what stands under them is ours.

1. **Purpose.** A window has one task, and the thing people came for is in view without scrolling or digging.
2. **Agency.** The user leads. Nothing opens, moves or takes the focus by itself. Every mode has a visible way out, and
   Escape is one. What was done can be taken back.
3. **Responsibility.** Say what a permission gives before asking for it, and what is stored where it is stored. Personal
   data is shown only where it is needed. Never make a screen easier at the cost of the login, the lock or a password.
4. **Familiarity.** One action has one name, one look, one key and one result everywhere. Known keys keep their known
   meaning. Every press gets an answer at once.
5. **Flexibility.** Everything works with the pointer, with the keyboard and with a screen reader, with large text, with
   either language, and on a small screen.
6. **Simplicity.** Show what is needed now; the rest is one step deeper, under a name that tells what is there. Simple is
   not empty: do not hide what is used every day.
7. **Craft.** The empty, the loading, the failed and the very long case are drawn too, not only the good one.
8. **Delight.** It comes from things working well together. An ornament that gets in the way of the task is removed.

## Ask or undo

| The action | What happens |
|---|---|
| can be taken back | is done at once; `Notice` says what was done and offers Undo |
| cannot be taken back and loses something | asks first: `Modal` or `Ask` |
| power off, restart, log out | always asks |
| can leave the user without a picture, a network or a login | is tried, and returns by itself without a confirmation |

- A question names the thing and the loss. The focus stands on Cancel. The button repeats the verb.
- Do not ask about ordinary things: people stop reading questions that come often.
- Undo says what it will bring back, and the thing that came back is brought into view.

## Feedback

| When | What the user sees |
|---|---|
| at the press | the part changes (`Press`, the tone) |
| the work is short | the result itself, no message about it |
| the work takes noticeable time | a word that names the work; `ProgressBar` when the progress is known; Cancel if it can be stopped |
| the work ends out of sight | one notification |
| it failed | what happened and what to do, beside the place where it happened |
| it is not available | the reason in words, beside it |

The weight of a message fits its weight for the user: a line in place, then `Notice`, then a notification, and a dialog
only for a decision.

## In place

- Change a thing where it is seen: rename in the row, drag to reorder, drag a level. A window of settings is for what has
  no place of its own.
- Whatever can be dragged can also be done from the keyboard or a menu.
- While something is dragged, show where it will land. Escape puts it back.

## For everyone

- **Text** has a contrast of at least 4.5 : 1; large (18 px) or bold text at least 3 : 1.
- **What is pressed** answers on 28 px, and never on less than 20. The picture may be smaller than the area: `HitArea`.
- **Colour is never alone**: a state also has a word, a shape or a mark.
- **A name** for a screen reader on every control, and on every button that has only an icon.
- **Large text** makes things taller; it does not cut words that matter.
- **Sound is never alone**: what is heard is also seen.

## Settings

Apple advises to have few settings. **Kvarts does not follow this: customization is our first principle.** What we take
from the advice instead:

- The default is good enough that most people never change it.
- Common settings come first, rare ones are folded under a named row, and search finds both.
- Do not ask for what the system can find out by itself.
- A setting shows its effect at once and can be reset alone.
- A setting that would break the login, the picture or the safety of the system says so.

## Where the two disagree

| Question | Apple | Kvarts |
|---|---|---|
| depth | translucent layers | tone and a hairline; no blur or shadow |
| corners | round | cut at 45 degrees; the user can make them round |
| labels of buttons | ordinary letters | ordinary letters. Capitals stay only on small service labels |
| numbers of pages and sections | only where they mean something | in Settings only; do not spread them further |
| colour | an accent colour | white for what is on, red for danger |

## Source

Apple, Human Interface Guidelines, <https://developer.apple.com/design/human-interface-guidelines/>: design principles
(version of 8 June 2026), accessibility, alerts, feedback, modality, settings, undo and redo. Read on 2026-12-26 and
retold in our own words; the pages may change later. The first pass over the system with these rules is `docs/HIG.md`.
