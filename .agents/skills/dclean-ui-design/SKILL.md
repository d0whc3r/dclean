---
name: dclean-ui-design
description: The design rules of the dclean React UI in apps/desktop and packages/ui. Use when you add or change a view, a panel, a table, a chart, a filter, or a link in the UI, or review a UI change.
---

# dclean UI design

The dclean UI is a dense desktop tool for one task: find the space that a developer can get back, and get it back safely. Each view answers one question with numbers first, and each number leads to the place where the user can act on it.

Read `design/mockup/` for the approved look. The tokens are in `packages/ui/src/tokens.css`, the shared components in `packages/ui/src/components` and `packages/ui/src/patterns`, and the app parts in `apps/desktop/src/components` and `apps/desktop/src/features/<section>`.

## Contents

- Desktop density
- Semantic color
- Data visualization
- Links between views
- Interactive states and keyboard access
- Empty and zero states
- Checks

## Desktop density

- Design for a window of 1280 px and more, and keep it usable at 768 px. The views use CSS grid with `minmax(0, 1fr)` tracks, so a wide table never pushes its card out of the window.
- Adapt a layout to the width step of the main content (`src/lib/width-step.ts`: wide, medium, narrow) with the `compact:` (medium or narrow) and `narrow:` variants of `index.css`, not with a media query. Below the wide step, side panels stack, and the Cleanup inspector and the Apps plan open in `SidePanel`, a drawer, and the Explorer details stack below the treemap, because they follow the row that the arrow keys move.
- Give each DataTable column that can go a `priority` (a higher number hides first). A hidden column shows its value on a second line of the row, and at the narrow step each row is a card. Sizes, the selection check box, and the main action have no priority. Show a path in a table cell with `ShortPath`, which shortens it in the middle.
- Use the `text-sm` body size in tables and panels. Put numbers in the `measured` class and align them right.
- Show a path with `PathText` from `apps/desktop/src/components/data.tsx`: the folder dim, the last name in the ink color. Never cut the last name.
- Put the main number of a view in its `ViewHead` sentence, for example "4.2 GiB freed by 12 cleanups".

## Semantic color

Color carries meaning, and a word or a shape always carries the same meaning too.

| Token | Meaning |
| --- | --- |
| `--color-primary` (amber) | the main action, caution, space freed for good |
| `--color-success` | safe |
| `--color-destructive` | dangerous, a permanent delete, a failure |
| `--color-info` | tool caches, a linked filter note |
| `--color-mark-trash` | the Trash: moved, not freed yet |
| `--color-mark-other`, `--color-mark-free` | other used space, free space |
| `--color-eco-<id>` | one hue per ecosystem: `js`, `rust`, `go`, `apple`, `python`, `jvm`, `brew` |
| `--color-hatch` | the cleanable share of a tile in the treemap |
| `--color-age-week`, `--color-age-month`, `--color-age-year`, `--color-age-older` | the age of the newest write in the treemap |

- Get an ecosystem color with `ecoColor()` and its name with `ecoName()` from `apps/desktop/src/lib/ecosystems.ts`. Get a safety color from `SAFETY_COLOR` there.
- Do not put a raw color in a component. Add a token to `tokens.css` first.

## Data visualization

- Put the largest or most urgent value first. Sort bars by size, and show at most the top 20 rows of a list.
- Label values directly: a byte size at the end of a bar or in a legend row, not only on an axis.
- Give each chart a text equivalent: an `ariaDescription` sentence, a `figcaption`, and a table in a `ShowData` fold ("Show data") (`features/analysis/Panels.tsx`).
- Charts use `@tanstack/charts`. Load it only on the Analysis route, so the main chunk stays under 500 kB. Use its `tooltip` extension for hover and keyboard focus. Put the rows, labels, and tooltip contents in a pure module such as `features/analysis/chart-data.ts`, with tests.
- Use short date ticks (`shortDay`, "Dec 7") and the ISO day in the tooltip and the table.
- Show the Trash apart from the space freed for good. A move to the Trash frees space only when the Trash is emptied.
- A stacked bar shows the share of each part in a tooltip, and hovering or focusing a part highlights its legend row (`features/overview/StackPanel.tsx`).

## Links between views

Every number that names a project, an ecosystem, a safety level, or a rule is a link to the view that acts on it.

- The URL filters and their parsers are in `apps/desktop/src/lib/links.ts`: `/cleanup?ecosystem=&safety=&project=&rule=`, `/caches?ecosystem=&rule=`, `/rules?q=`, `/history?q=&failed=1`, and `/explorer?path=`. A value of the wrong type becomes undefined, so an old link still opens the view.
- A view that a link filtered shows `LinkedFilter` (`components/LinkedFilter.tsx`) with what the filter keeps and a "Show all" button.
- A new filter goes into `links.ts` with a test in `links.test.ts` that fails when the filter is lost.

## Interactive states and keyboard access

- Every control has hover, `focus-visible` (an outline), active, and disabled states. A disabled action says why, in a note or a title.
- A link or a button is a real `a` or `button`, reachable with Tab, never a `div` with a click handler.
- A chart point and a bar part take focus and show the same tooltip as on hover.
- Dialogs and popovers come from `packages/ui` (base-ui). They sit above the sticky header and the selection bar.
- A destructive action asks first, and says what it removes and how much.

## Empty and zero states

- An empty list says what is missing and what to do, in one sentence.
- A zero shows as "none" or "0 B", never as an empty cell.
- A loading view shows `SectionPending` with what it reads. A failed load shows `Failure` with the error and a way to retry.
- A chart with no data shows its caption only, never empty axes.

## Checks

Run `make check` and `pnpm run test`. Check a layout change in `dclean web` with Chrome DevTools at 1280 px and at 1686 px, and save a screenshot.
