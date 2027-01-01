# Ossia Design System

Design primitives, visual language, and UI rules for Ossia's desktop management
window, browser library, and score workspace. Consult this specification before
adding or changing UI components and styles in `packages/desktop` or `packages/ossia-score-viewer`.
Shared buttons, menus, tooltips and segmented controls live in
`packages/ossia-score-viewer/src/components/`. The public score page uses the application
theme inside the viewer and the website theme on the catalog.

---

## 1. Brand Identity & Design Principles

Ossia is a local-first, AI-native music notation studio. Its interface should
feel like a finely engraved score desk: quiet, legible, tactile, and precise.

### Brand Mark

- **App Icon** (`ossia-icon.svg`): Warm gold squircle tile (`rx="57"` on
  `256×256`), gradient `#ffe993 → #ffda63 → #f5af12`, rim highlight
  `#fff8d7 → #c87e00`, with a deep charcoal-ink repeat-bar emblem (`#242017`).
- **Wordmark** (`ossia-logo.svg`): Italic serif `Ossia` mark rendered in pure
  ink in light mode and inverted white in dark mode. Never tint the wordmark
  gold.

### Two Visual Surfaces

1. **Application UI** (`packages/desktop` — management window, library, score view):
   Neutral cool-balanced paper-gray canvas (`--page`) with crisp white surfaces
   (`--surface`) and restrained brand gold (`--accent`). Neutral chrome keeps
   musical scores and notation as the visual hero.
2. **Marketing Website** (`website/`): Warm cream paper (`#faf8f2`), warm sand
   (`#f2ead8`), serif display headings, and `#f8bf38` gold. Do not copy
   website warm-paper hex values into application chrome.

### Core UI Principles

- **Quiet chrome, clear hierarchy**: Use spacing, typography weight, and subtle
  `1px` hairlines before adding color or shadows.
- **Purposeful containers (surface balance)**:
  - **Do not add unnecessary boxes**: Never nest card-inside-card ("box-in-box")
    or wrap standalone helper text, links, or empty states in bordered frames.
  - **Keep purposeful white surface containers**: Because `--page` is soft gray,
    grouped settings rows, lists, and primary panels should sit on `--surface`
    cards so crisp white surfaces balance the gray canvas and prevent the window
    from feeling overly gray.
  - **Maximum container nesting depth = 1** on a page canvas (`--page` →
    `--surface` card with internal `1px` dividers). Never place bordered gray
    sub-cards inside bordered white cards.
- **Native desktop restraint**: Controls should feel crisp and predictable on
  macOS, Windows, and Linux—no flashy glows, heavy shadows, or marketing-style
  gradients inside settings panels.

---

## 2. Color Primitives & Semantic Tokens

Use one canonical semantic token set across `packages/desktop`. Never hardcode hex or
`rgb()` values inside component stylesheets when a semantic token applies.

### Canonical Palette

| Role               | Token                    | Light                                                | Dark                                                 | Usage                                                                                |
| ------------------ | ------------------------ | ---------------------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------ |
| App canvas         | `--page`                 | `#f4f4f6`                                            | `#1c1c20`                                            | Window background, workspace backdrop                                                |
| Sidebar            | `--sidebar`              | `#f7f7f9`                                            | `#202024`                                            | Left navigation rail                                                                 |
| Surface            | `--surface`              | `#ffffff`                                            | `#29292f`                                            | Cards, inputs, buttons, popovers, dialogs                                            |
| Active surface     | `--active`               | `#ffffff`                                            | `#323239`                                            | Active nav item, active segmented thumb                                              |
| Control track      | `--track`                | `#eaeaf0`                                            | `#18181b`                                            | Segmented track, inset recessed troughs                                              |
| Hover surface      | `--hover-surface`        | `color-mix(in srgb, var(--text) 7%, var(--surface))` | `color-mix(in srgb, var(--text) 8%, var(--surface))` | Neutral interactive hover fill                                                       |
| Primary text       | `--text`                 | `#25252a`                                            | `#ededf1`                                            | Headings, labels, primary body                                                       |
| Muted text         | `--muted`                | `#686872`                                            | `#a1a1aa`                                            | Descriptions, metadata, group headings (WCAG AA ≥ 4.5:1 on `--surface` and `--page`) |
| Hairline border    | `--line`                 | `#e5e5ea`                                            | `#38383f`                                            | Card outlines, row dividers, control borders                                         |
| Brand gold         | `--accent`               | `#f2b91e`                                            | `#ffd35c`                                            | Solid primary CTA fills, checked boxes, active underlines                            |
| Accent contrast    | `--accent-contrast`      | `#242017`                                            | `#242017`                                            | Text/icons placed directly on solid `--accent`                                       |
| Accent text        | `--accent-text`          | `#805900`                                            | `#ffd35c`                                            | Text links, accent icons, labels on `--surface` / `--page`                           |
| Accent border      | `--accent-border`        | `#a06d00`                                            | `#ffd35c`                                            | Strong accent stroke (checkboxes, focus accents)                                     |
| Accent tint bg     | `--accent-subtle`        | `#fff4d1`                                            | `#473c22`                                            | Soft badge, active chip, experimental notice fills                                   |
| Accent tint border | `--accent-subtle-border` | `#ebd284`                                            | `#7d6833`                                            | Soft badge, active chip, experimental notice borders                                 |
| Success            | `--success`              | `#138847`                                            | `#5cdc91`                                            | Running service dot, connected status, success toast                                 |
| Warning            | `--warn`                 | `#a3650f`                                            | `#f4bd6b`                                            | Conflicts, update required, non-blocking warnings                                    |
| Danger             | `--danger`               | `#c7473e`                                            | `#ff9389`                                            | Destructive actions, errors, stop-service confirms                                   |
| Info / Link        | `--info`                 | `#1559b6`                                            | `#8abaff`                                            | Informational notices, demo links                                                    |

> **Namespace bridge**: Score views currently define `--paper`, `--ink`,
> `--ink-soft`, `--rule`, and `--bad`. When refactoring or sharing primitives in
> `packages/desktop/src/components/`, alias those to the canonical tokens above so
> every component works identically in both management and score contexts.

### Color Usage Rules

1. **Brand gold contrast rule**: Solid `--accent` (`#f2b91e`) has only `1.76:1`
   contrast against white. **Never** use `--accent` for text or small thin icons
   directly on light `--surface` or `--page`. Use `--accent-text` (`#805900`)
   for text/icons on light surfaces, and pair solid `--accent` fills exclusively
   with `--accent-contrast` (`#242017`).
2. **Switch polarity**: Keep `--switch-on` neutral charcoal (`#24242a` + white
   thumb) in light mode so pages with many enabled models/sounds do not turn
   into visual yellow noise. In dark mode, use `--accent` (`#ffd35c` + `#242017`
   thumb) so active switches stay clearly legible against dark surfaces.
3. **Score paper invariant**: Rendered score sheets and card previews always use
   a paper-bright surface (`#ffffff` in light mode, warm `#e5e4e0` in dark mode)
   so black engraved notation remains crisp without inverting musical ink. Mark
   populated preview containers with an explicit class (e.g., `.has-image`)
   rather than relying on `:has()`, which macOS 12 WebKit does not support.
4. **No stray raw colors**: Do not introduce one-off hex colors (`#d90000`,
   `#d94f48`, `#b52e25`, `#c43b31`, `#fff1bd`, `#e6e7eb`, etc.). Always use
   semantic tokens (such as `--danger` for error text in both management and
   score export dialogs) with explicit light/dark fallbacks in
   `legacy-webkit.css`.
5. **Lightbox & overlay contrast**: Close buttons and floating controls placed
   over score images or lightboxes (e.g., `.skills-image-dialog`) must sit on a
   high-contrast scrim (`rgb(16 16 20 / 72%)` or a translucent dark pill button
   backdrop) so white icons never disappear over bright white score corners.

---

## 3. Typography

### Font Stacks

- **UI Sans**: `-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', sans-serif`
- **Monospace**: `'SFMono-Regular', Menlo, Consolas, monospace`

### Type Scale

Use only the scale below. Avoid intermediate sizes (`10px`, `17px`) and
fractional variable weights (`550`, `620`, `650`, `660`), which snap
inconsistently across macOS and Windows font stacks.

| Role                                                    | Size   | Line Height | Weight        | Notes                                                     |
| ------------------------------------------------------- | ------ | ----------- | ------------- | --------------------------------------------------------- |
| Page title (`h1`)                                       | `22px` | `1.3`       | `600`         | Tracking `-0.02em`                                        |
| Dialog title (`dialog h2`)                              | `18px` | `1.35`      | `600`         | Tracking `-0.015em`                                       |
| Section heading (`h2`)                                  | `15px` | `1.4`       | `600`         | Skills categories, empty-state titles                     |
| Primary body / Nav / Card title                         | `14px` | `1.5`       | `400` / `600` | `600` for card titles & breadcrumbs                       |
| Row label / Page description                            | `13px` | `1.5`       | `500` / `400` | `500` for `.setting-label`, `400` for `.page-description` |
| Secondary / Group title / Compact control / Helper note | `12px` | `1.55`      | `400` / `500` | Minimum readable size for Chinese multi-line notes        |
| Micro metadata / Badges / Timestamps                    | `11px` | `1.4`       | `500` / `600` | Short single-line tags, badges, timestamps only           |

### Typographic Rules

- **Numeric alignment**: Apply `font-variant-numeric: tabular-nums` to version
  numbers, timestamps, download percentages, file sizes, and page counters.
- **Line measure**: Constrain multi-line prose and page descriptions to
  `max-inline-size: 680px`–`720px`.
- **Label wrapping**: Allow `.setting-label-with-badge` to wrap naturally on
  narrow widths; do not combine `flex-wrap: wrap` with `white-space: nowrap` on
  the same container.
- **WebKit safety**: Do not rely on `text-box: trim-both` until macOS 12 WebKit
  is dropped.
- **Root size parity**: Shared primitives in `packages/desktop/src/components/` must
  define explicit `px` heights and padding (or share one root font size) so
  controls do not render at different pixel sizes between the `14px` management
  window and the `15px` score workspace.

---

## 4. Spacing, Radii, Elevation & Layout

### Spacing Grid (4px Base)

Use multiples of `4px`: `4, 8, 12, 16, 20, 24, 32, 40`. Use `2px` or `6px`
strictly for micro-adjustments inside compact controls (segmented track padding,
icon-to-label gap). Avoid arbitrary values (`7, 9, 11, 13, 18, 22, 26, 30px`).

### Border Radius Scale

Follow concentric rounding (`inner = outer - padding`) for nested elements:

| Token           | Value         | Usage                                                                                                                    |
| --------------- | ------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `--radius-xs`   | `4px`         | Inline badges (`.setting-badge`), inline code spans                                                                      |
| `--radius-sm`   | `6px`         | Icon buttons, segmented inner buttons (`26px` inside `8px` track with `2px` padding)                                     |
| `--radius-md`   | `7px` / `8px` | `7px` for compact `30px` row buttons/inputs/selects; `8px` for standard `32px` buttons/inputs/chips and segmented tracks |
| `--radius-lg`   | `12px`        | Grouped cards (`.settings-list`, `.skills-list`), nav active item, notice banners, toasts, score previews                |
| `--radius-xl`   | `16px`        | All modal dialogs (unify across service, skills, agent guide, and release notes dialogs)                                 |
| `--radius-pill` | `999px`       | Switches, header update pill, pill action buttons                                                                        |

### Elevation & Borders

- **Static grouped containers**: `1px solid var(--line)`, **no box-shadow**.
- **Active raised controls** (`.nav-item.is-active`, active `.segment-button`,
  active filter toggle, grid `.score-preview`): `1px solid var(--line)` +
  `--shadow-sm` (`0 1px 2px rgb(20 20 30 / 8%), 0 4px 12px rgb(20 20 30 / 3.5%)`
  light; `0 1px 2px rgb(0 0 0 / 24%)` dark). Inside grouped list cards
  (`.score-collection.is-list`), keep thumbnails flat (`1px solid var(--line)`,
  no shadow or image drop-shadow) so they sit cleanly inside the container.
  Never apply light-mode white radial gradients or strong white inset top
  highlights (`rgb(255 255 255 / 45%)`) to dark surfaces—they create glare halos
  on empty/loading dark cards.
- **Menus & popovers**: `1px solid var(--line)` + `0 16px 40px rgb(0 0 0 / 18%)`.
- **Modal dialogs**: `1px solid var(--line)` + `0 20px 64px rgb(0 0 0 / 22%)` +
  backdrop `rgb(0 0 0 / 28%)`.

### Management Window Layout

- **Window size**: Default `1080 × 720`, minimum `860 × 560`.
- **Sidebar**: `236px` fixed (`200px` at `<= 840px`). Brand bar height matches
  header (`50px`); macOS overlay traffic lights reserve
  `padding-inline-start: 96px`. Keep navigation airy at default window heights
  (`nav-item` `40px`, group gap `24px`, heading bottom margin `6px`), and gently
  compact under `@media (max-height: 620px)` (`nav-item` `36px`, group gap
  `16px`) so all items remain visible at the `560px` minimum height without
  cramping the default `1080 × 720` layout.
- **Header & Content Alignment**: Both `.page-header` and `.page-content` use
  the **same horizontal padding** (`32px` desktop, `24px` at `<= 840px`, `16px`
  at `<= 580px`) so the breadcrumb aligns vertically with the page `h1`. Style
  `.breadcrumb-divider` at ~45% `--muted` (never `--line`, which disappears on
  `--page`).
- **Page Switch Behavior**: Switching sidebar pages must reset `.page-content`
  `scrollTop = 0` so scrolled state from one page never clips the top of the
  next page.
- **Fluid workspace & prose measure**: Management settings, agent, sound, and
  score pages expand fluidly to fill the workspace so white `--surface` cards
  keep balancing the `--page` canvas on wide windows without leaving a large
  empty gray margin on the right; keep multi-line descriptions constrained to
  `max-inline-size: 720px` for comfortable reading. `Skills` keeps its centered
  catalog column (`max-width: 980px`).
- **Page vertical rhythm & proximity**:
  - `.page-content`: `padding: 24px 32px 40px`
  - `.page-section`: `gap: 20px` (consistent across every page)
  - `.page-intro`: `gap: 6px`
  - `.settings-groups`: `gap: 24px`
  - Section dividers (`.settings-divider`): top spacing must exceed bottom
    spacing (e.g., `margin-block: 8px -8px` inside a `24px` grid, or group
    wrapping) so the divider visually binds to the cards **below** it rather
    than the intro **above** it.
  - `.settings-group-title`: `margin: 0 0 8px 2px`
  - `.settings-row`: `min-height: 52px`, `padding: 12px 16px`, `gap: 16px`

---

## 5. Base Component Primitives

### Two Control Sizes Only

Eliminate mixed `28 / 30 / 32 / 34 / 36px` heights. Every inline control uses
one of two sizes depending on its container:

| Density      | Height | Font Size     | Radius | Padding (H) | Where to Use                                                                                                        |
| ------------ | ------ | ------------- | ------ | ----------- | ------------------------------------------------------------------------------------------------------------------- |
| **Compact**  | `30px` | `12px`        | `7px`  | `11px`      | Inside `.settings-row` (inputs, selects, secondary buttons, segmented controls `26px + 2px×2`, skills pill actions) |
| **Standard** | `32px` | `12px`–`13px` | `8px`  | `12px`      | Page toolbars (`My Scores`, `Skills`), dialog footers, action rows, agent chips, card icon buttons `32×32`          |

> **Alignment rule**: Every control placed on the same horizontal row (e.g.,
> search input + sort segmented + layout segmented + archive filter; or token
> input + Save button) MUST have the exact same outer height.

### Button Variants

Use four semantic button variants instead of creating page-specific button
classes:

| Variant          | Default Fill & Border                                                                                              | Text Color                                          | Usage                                                                                             |
| ---------------- | ------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| **Primary**      | Solid `--accent` bg & border                                                                                       | `--accent-contrast` (`#242017`)                     | At most **one** per dialog or view: primary CTA (Update, Save, Start Service, Apply, Copy Prompt) |
| **Secondary**    | `--surface` bg, `1px solid var(--line)`                                                                            | `--text`                                            | Standard actions (Open, Export, Retry, Cancel, My Skills, row actions)                            |
| **Ghost / Text** | Transparent bg & border                                                                                            | `--text` (neutral) or `--accent-text` (link-action) | Low-emphasis actions (Close in release notes, Clean Now, Check for updates, external text links)  |
| **Danger**       | `--surface` bg (or 10% `--danger` tint on confirm), `1px solid color-mix(in srgb, var(--danger) 40%, var(--line))` | `--danger`                                          | Destructive confirmations (Stop Service, Delete, Disable LAN)                                     |

- **Primary CTA hover consistency**: Hovering a solid `--accent` primary button
  must **darken slightly** (`filter: brightness(0.94)` or a subtle mix toward
  `--accent-contrast`) across both management and score dialogs—never lighten
  toward `#fff`, which reduces contrast on warm gold.
- **Icon Buttons**: Square `28×28` (compact/header/row, `14–16px` icon) or
  `32×32` (toolbar/card, `16px` icon), `6px` radius, transparent default,
  `--hover-surface` on hover. Keep hover background consistent across all icon
  buttons.
- **External Link Icons**: Use one consistent `13–14px` `ExternalLink` icon
  with `--muted` default, `--text` hover (`transition: color 120ms ease`), and
  a single `4px` leading margin (never mix a literal space + `4px` margin on
  some rows and `4px` only on others).
- **Checkboxes**: Use the shared Radix `.ui-checkbox` (`--accent` fill with
  `--accent-contrast` check) rather than inventing ad-hoc custom checkboxes
  with different fill colors or harsh focus outlines.

### Form & Selection Controls

- **Input & Textarea**: `--surface` bg, `1px solid var(--line)`, `--text` fg,
  `--muted` placeholder. Border deepens subtly on hover; soft focus ring on
  focus.
- **Select**: Match the context control height (`30px` inside `.settings-row`,
  `32px` standalone), `1px solid var(--line)`, `--surface` bg, custom chevron,
  and explicit hover + focus states matching `Input`.
- **Segmented Control**: Track uses `--track`, `padding: 2px` (compact, inner
  button `26px` → `30px` total, `8px` outer / `6px` inner radius) or
  `padding: 3px` (standard, inner button `26px` → `32px` total). Active button
  uses `--active` + `1px solid var(--line)` + `--shadow-sm`.
- **Switch**: `38×22px` pill, `16px` circular thumb (`3px` inset, `160ms ease`).
  Provide subtle hover feedback on the track when enabled. Compact popover
  switches (e.g., tempo metronome) must still pair active `--accent` tracks with
  a dark `--accent-contrast` thumb—never a white thumb on light gold.

### Dialogs

All modal dialogs across management and score views share one consistent frame:

- **Radius**: `16px` (`--radius-xl`) across all modal dialogs (avoid `12px` in
  score dialogs vs `16px`/`18px` in management dialogs).
- **Backdrop**: Consistent scrim (`rgb(0 0 0 / 28%)` in desktop management;
  `rgb(10 10 14 / 44%)` with optional `blur(5px)` over dense score canvases).
- **Surface**: `--surface` for reading and form dialogs (Release Notes, Edit
  Skill, Agent Guide, Export, Confirm); `--page` only when the dialog body
  houses grouped `.settings-list` cards (Service Dialog, My Skills).
- **Anatomy & Padding**:
  - Header: `14px 24px`, `1px` bottom divider (omit divider only for minimal
    reading dialogs if spacing clearly separates header and body), `18px` title
    - `28×28` close `icon-button` on the right. Avoid decorative platform-specific
      window dots (macOS traffic lights) inside cross-platform dialogs unless the
      dialog explicitly frames a simulated window preview.
  - Content: `20px 24px` (symmetric left/right padding), vertically scrollable.
  - Footer: `12px 24px`, right-aligned actions (`gap: 8px`), uniform `12px`
    button typography (`height: 32px`) across every dialog (including Release
    Notes), secondary / cancel on left, primary CTA on right. Avoid stacking
    two modal backdrops visibly when transitioning between nested dialogs.

### Feedback, Model Rows & Destructive Confirmations

- **Row trailing control order**: Always anchor the primary enable `Switch` on
  the far right edge of a row, placing secondary/destructive controls to its
  left (`[Status/Progress] [Secondary Action] [Delete] [Switch]`) consistently
  across model pages, sound rows, and `MySkillsDialog`.

- **Tooltips**: Use the shared Radix `Tooltip` (`.ui-tooltip-content`) for
  custom hover tooltips. Do not add CSS `data-tooltip` pseudo-elements with
  hardcoded colors (and ensure all tooltips adapt cleanly to light/dark themes).
- **Model & Download Rows**: Keep download progress (`tabular-nums` percentage),
  retry/cancel/delete actions, and error reporting identical across all model
  and sound rows. Show transient download failures via Toast; if an inline error
  persists inside a row, style it with `--danger` rather than muted gray.
- **Destructive Confirmations**:
  - _Lightweight item removal_ (delete archived score, delete downloaded model,
    remove skill): In-place two-step confirm button (`is-confirming` pill with
    consistent danger border + tinted fill + short confirm label), dismissed on
    outside click, `Escape`, or blur.
  - _System-level impact_ (Stop Service, toggle LAN access): Inline
    `.confirm-card` tinted with `--danger` (or `--accent` for enabling LAN).
- **Empty / Loading / Error States**: Always render inside a structured state
  block (centered `28–32px` muted icon, `15px` title, `13px` muted explanation,
  optional `Secondary` or `Primary` recovery button)—never bare unstyled `<p>`
  or `<div>` text.

---

## 6. Interaction States & Focus Rules

Every interactive element must implement all applicable states smoothly:

| State                      | Rule                                                                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Transition**             | `120ms ease` for `background-color`, `border-color`, and `color`; `100ms ease` for press transforms. Disable under `prefers-reduced-motion: reduce`.                                                                                                                                                                                                                                                            |
| **Hover**                  | Every clickable control—including `select`, `switch`, connected `agent-chip`, category tabs, and inline external links—must visually respond on hover (`--hover-surface` or subtle border/color shift).                                                                                                                                                                                                         |
| **Active (Press)**         | Subtle tactile response: `transform: scale(0.98)` on buttons/chips (never excessive `0.96`) or slightly deeper background mix.                                                                                                                                                                                                                                                                                  |
| **Focus (Keyboard)**       | Keep `:focus { outline: none; }` to avoid harsh native outlines on pointer clicks and dialog closes. Style `:focus-visible` with a **soft, low-saturation `box-shadow` ring** (`box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 34%, transparent)` on controls; `24%` tint + accented border on inputs) so focus rings follow rounded corners cleanly and never show dark solid brown `#a06d00` borders. |
| **Focus Timing (Dialogs)** | Closing a dialog opened by mouse/pointer must **not** leave a visible focus ring on the trigger button. Restore visible focus only when the dialog was invoked or dismissed via keyboard interaction.                                                                                                                                                                                                           |
| **Disabled**               | Consistent `opacity: 0.48` and `cursor: not-allowed` across all disabled controls. Avoid mixing `cursor: not-allowed` and `cursor: default` randomly.                                                                                                                                                                                                                                                           |
| **Busy / Loading**         | Keep `aria-busy="true"` with `14–16px` `.spinner` or text swap; use `tabular-nums` for progress percentages to prevent horizontal jitter.                                                                                                                                                                                                                                                                       |

---

## 7. Implementation & WebKit Guardrails for Agents

1. **macOS 12 WebKit compatibility**: Whenever you introduce `color-mix()`,
   `@container`, or `subgrid`, add matching light and dark fallbacks in
   `packages/desktop/src/legacy-webkit.css` and verify both themes. Avoid `:has()`
   for critical visual states (such as dark-mode score thumbnail backgrounds);
   toggle an explicit class in JSX instead.
2. **Keep stylesheets modular**: Put shared tokens in one token sheet, shared
   primitives in `packages/desktop/src/components/`, shell chrome in `shell.css`,
   and page styles in their own page CSS file. Never append unrelated global
   helpers to page-specific stylesheets.
3. **Reuse before creating**: Before adding a new button, badge, dialog, or
   notice class, check existing primitives in `packages/desktop/src/components/` and
   `packages/desktop/src/main/styles/`.

### Pre-Merge UI Checklist

- [ ] No hardcoded hex/rgb colors outside token definitions (and matching dark
      theme values + `legacy-webkit.css` fallbacks exist).
- [ ] All controls on the same horizontal row share the same outer height
      (`30px` compact or `32px` standard) and consistent radius.
- [ ] Spacing values stay on the `4px` grid; header and content left edges align.
- [ ] Containers follow the max-depth-1 rule (white cards balance gray canvas;
      no unnecessary nested boxes).
- [ ] Every interactive control has smooth hover, press, disabled, and soft
      keyboard `:focus-visible` states; pointer dialog close leaves no stray
      focus outline.
- [ ] Light mode, dark mode, narrow window (`860×560`), and `zh-CN` / `en-US`
      copy lengths have been checked.
