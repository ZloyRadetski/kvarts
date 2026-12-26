# Words

1. **Plain verbs, addressed to the reader.** Say what it does in their words, not how it is built.
2. **Name the consequence before it happens.** "Log out now?" / "Every open program closes, and unsaved work is lost." /
   "Log out".
3. **An error says what happened and what to do next.** "Could not install the theme: the file is damaged. Download it
   again."
4. **Calm.** No exclamation marks, emoji, jokes about failures or praise of ourselves.
5. **Sentence case in every string.** Buttons show it as it is written. Capitals of service labels and lines are a setting of the font
   (`font.capitalization`), and the ready parts already set it.

| Kind | Final period | Example |
|---|---|---|
| title, row, button, label | no | Corner shape |
| short explanation under a row | no | How far window corners are cut |
| a lead, a dialog, an error, a notice | yes | Some options need a restart. |
| a question in a title | question mark | Remove this theme? |

**Buttons** say their verb: Apply, Remove, Try again. The button of a question repeats its verb and stands beside Cancel.
Never "OK" or "Yes".

**Nothing to show** gets a line that says so and what fills it (`MenuNote`). **Not available** gets the reason.

**Numbers.** A place in a sequence is mono with a leading zero: `01 / 05`. A count of things is a plain number: `7 files`, not `07`. Units follow with a space: `16 GB`,
`120 MB/s`, `64 %`. Values that change use digits of equal width, so nothing jumps.

**Separators.** ` / ` in a path on the service line, ` · ` between facts, `…` at the end of an action that opens a window.

**Translation.** Every string goes through `I18n.tr("…")`, with `trn` for counts and `trc` for a word that needs context,
and gets a Russian translation in the same change. Russian is about a third longer: check the layout with it. Do
not glue sentences from pieces. See `docs/LOCALIZATION.md`.
