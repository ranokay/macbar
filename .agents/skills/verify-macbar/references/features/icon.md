# Icon states

The item's icon shows one of four states: a red disc with an exclamation mark for a problem, a ring with a dot for something to do, a dashed ring for can't tell, and a ring with a check mark for all clear. The last three are template images that follow the menu bar's colour.

## Sub-features

- icon.problem: a doctor `fail` (breakage, including doctor's own low-disk row); macbar keeps no disk threshold of its own.
- icon.todo: a doctor `warn` (drift or clutter), commits not applied from HEAD or main, a checkout behind GitHub, or a passing update PR.
- icon.unknown: a `mac` command fails, the checkout is missing, or a doctor row is `unknown`.
- icon.clear: none of the above.

## How to get to it (user POV)

- Look at the menu bar; the icon changes after each refresh.

## Driving it with verify:macbar

Preconditions: baseline.

- Problem: `launch --scenario problem`, then, with no menu open, `screenshot --out <dir>/icon-problem.png`; the red disc shows in the crop of the menu bar around the item.
- Something to do: `launch --scenario todo`; the ring with a dot shows.
- Can't tell: `launch --scenario unknown`; the dashed ring shows.
- All clear: `launch --scenario clear`; the ring with a check shows.
- Run `stop` between scenarios.

## Gotchas

- Before the first reading finishes the icon is the dashed ring; `launch` waits until it has read everything.
- A menu bar manager may hide new items; see the skill's Doctor section.
