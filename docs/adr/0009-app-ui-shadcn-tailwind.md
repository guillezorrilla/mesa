# ADR-0009: The app's screens are built from shadcn/ui components on Tailwind, with lucide icons

Status: accepted
Date: 2026-09-26

## Context

The app's screens (Board, Projects, Receipts, Doctor, Help) were raw `<button>`, `<table>`, and `<dialog>` elements styled by one global stylesheet: nothing was reusable, and every screen restyled by hand. The owner asked for a component library (shadcn/ui), Tailwind alongside it, an icon library, and reusable components (#99). The remaining P2b screens (#71, #72, #75, #76) build on what is chosen here.

shadcn/ui is not a dependency but source copied into the repo (`apps/desktop/src/components/ui/`), over Radix primitives and Tailwind, so the components are Mesa's to read and change; lucide-react is its default icon set.

## Decision

- Tailwind CSS v4 through `@tailwindcss/vite`; `src/style.css` holds only Tailwind's entry, the fonts, and the theme tokens. Versions at decision time: tailwindcss 4.3.3, @tailwindcss/vite 4.3.3, shadcn CLI 4.21.0 (new-york style), radix-ui 1.6.7, lucide-react 1.48.0, class-variance-authority 0.7.1, clsx 2.1.1, tailwind-merge 3.7.0, tw-animate-css 1.4.0.
- Components: `components/ui/` holds shadcn's primitives (Button, Input, Textarea, Table, Badge, Dialog, Card, Label, RadioGroup, Alert), added with `pnpm dlx shadcn@latest add`; `components/` holds Mesa's shared ones (StateBadge, PageHeader, Toast, Terminal, LogBox, ProfileSummary); a screen with several parts gets a folder (`screens/board/`: rows, the row, the tree toggle, received prompts, the New session dialog, terminal panels, and the `useBoard` look loop).
- The theme is shadcn's CSS variables over a cool neutral base, plus one `--state-*` token per Session state; the wait states are the only warm colour, so a session that needs a person stands out. Light and dark follow the system (`prefers-color-scheme`); there is no switch.
- Type is IBM Plex Sans with IBM Plex Mono for ids, times, and output, bundled through @fontsource (Latin only), since the app runs offline.
- Toasts are Mesa's own over shadcn's Alert, not Sonner: they dedupe repeats and stay until dismissed, and tests read them synchronously.
- The project picker stays a native `<select>` styled as shadcn's Input, so the form reads it and a project whose folder is gone is a disabled option.
- Tests keep their `data-testid`s; `renderWithMesa`'s `byTestId` searches the whole document, since Radix dialogs render in a portal.

## Evidence

`pnpm verify` green with every `App.test.tsx` case kept; the only assertion changes are those the components force (a Radix dialog's `data-state`, the RadioGroup's `role="radio"`) or the move from inline styles and class names to data attributes (`data-state` on StateBadge, `data-health` on the doctor verdict, `data-managed` on a row). A headless Chrome render of the built bundle showed the layout, the fonts, and the dark theme.

## Consequences

- A new screen or element uses the shared components; a missing primitive is added with `pnpm dlx shadcn@latest add <name>` into `components/ui/`, and a Mesa-specific one goes in `components/`.
- Colours come from the theme tokens, never literal values in a component.
- After `shadcn add`, check the new file's imports and `package.json`: shadcn's resolver misreads the `@/` alias here, writes `import { cn } from "cn"`, and installs an unrelated `cn` package; point the import at `@/lib/utils` and `pnpm remove cn`.
- shadcn's components are Mesa's code now: an upstream fix is pulled in by re-adding the component, reviewing the diff.

## Amendment 2026-09-26: confirmations and alerts are two toast tones (#129)

One channel made every confirmation ("Stopped session a1b2") look like a failure: it wore the warm wait colour, stayed until dismissed, and a second identical one (sending "hello" twice) showed nothing. The owner chose two tones (#129, option b):

- `toast(text, tone)` takes `confirmation` or `alert` (the default, for a failed command). An action returns its message with its tone: `said()` is a confirmation, or an alert when the command's data carries a warning (no receipt, a skill not synced), and `warned()` is a command's own warning as an alert.
- A confirmation is neutral (a muted check icon), shows every time, and goes by itself after `CONFIRMATION_MS` (4 s).
- An alert keeps the first decision: warm (the wait colour's warning icon), shown once however often it comes, and it stays until dismissed.
- Each toast carries `data-tone`, so tests read the tone as they read the text.

Evidence: `apps/desktop/src/App.test.tsx` "a confirmation is neutral, shows every time, and goes by itself" and "a failure, or a confirmation with a warning, is an alert: warm, once, and it stays", with vitest's fake timers; letting a confirmation dedupe or stay, or an alert go by itself, fails one of them.

## Amendment 2026-09-26: one dialog frame, shadcn's native select, and the parts as they are now (#131, #149)

- The project picker is shadcn's `NativeSelect` (`components/ui/native-select.tsx`), still a native `<select>`, so the form reads it and a project whose folder is gone is a disabled option. It replaces the Decision's hand-copied Input classes. It was added with `pnpm dlx shadcn@latest add native-select`, and the `cn` gotcha under Consequences applied: the registry item imported `cn` from an npm package of that name, so the import points at `@/lib/utils` and the dependency is gone. Its wrapper is `w-full`, as Input is.
- The Board's four dialogs (New session, Hand off, Rename, Remove) share one frame, `components/layout/ActionDialog.tsx`: a modal with a title, a description, the fields, and Cancel beside a submit that is disabled while acting. `BoardScreen` keeps one open-dialog state.
- The Decision's lists, as the code has them now. `components/ui/`: Alert, Badge, Button, Card, Checkbox, Dialog, Input, Label, NativeSelect, Progress, RadioGroup, Table, Textarea. `components/`: ActionDialog, ContextBar, LogBox, PageHeader, ProfileSummary, StateBadge, Terminal, Toast. `screens/board/`: rows, the row and its menu, the tree toggle, received prompts, the New session, Hand off, Rename, and Remove dialogs, terminal panels, and the `useBoard` look loop.
- What the app shares with the CLI at run time comes from core's pure entry, `@mesa/core/browser` (ADR-0008 amendment): how a row's label, branch, and numbers read, and which states are final or waiting. The app keeps no copy of those rules.

## Amendment 2026-09-26: a toast may link, and the Receipts screen and Run skill (#33)

- A toast may carry one link (`toast(text, tone, link)`): following it goes elsewhere in the app and dismisses the toast. The first is a skill run's end, whose link opens its receipt: the App keeps the screen and the selected receipt, so the link needs no router (the five screens are still a button row).
- The Receipts screen is one file, `screens/ReceiptsScreen.tsx`: the list (a Table) with its type (NativeSelect) and session (Input, applied on Enter) filters, and beside it the receipt selected, with its frontmatter and a decisions table, each answer's top probability as a Progress bar. A status wears the theme's colours: failed the failed state's, blocked (the guardrail's) the warm wait colour.
- `screens/board/` adds the Run skill dialog, over ActionDialog like the others, and the two fields it shares with New session: `AgentField` and `ProjectSelect`. The guardrail's dialog serves Send and Run skill alike.
- The Board runs a skill outside `useAct`'s one-at-a-time lock: a run takes minutes, and the Board's other actions stay free meanwhile.

## Amendment 2026-09-27: workspace navigation replaces the Run skill and Receipts screens (#268)

The #33 screens above described the earlier five-screen app. The workspace brief for #268 changes that navigation: the app now opens with a project and session workspace, a Search Mesa palette, and Board/Grid views. The Run skill dialog and top-level Receipts screen are removed from the app. Skills still run through session terminal invocation and the core/CLI APIs; receipts remain available through core and `mesa receipts`. Shared shadcn components and the theme decision remain in force.

## Amendment 2026-09-27: knowledge stays in project and session context (#274)

Project and session workspaces show filtered decision, guardrail, and vault-change receipts through the same CLI read used by `mesa receipts`. A vault-change row opens its exact note in Obsidian. Routine session activity has no receipt row, and no global feed was added.

## Amendment 2026-09-28: session selection and archive action (#265)

The workspace sidebar uses the existing warm `--ring` interaction accent for the selected tab and session, and the archive confirmation uses it with a dark foreground token. Session state badges still use the `--state-*` tokens; waiting remains the only warm state. App menus use the shared shadcn DropdownMenu primitive.

## Amendment 2026-10-13: a refreshing read alerts a failure once

A read that refreshes by itself (`useCommand`, the Session Board's two-second look) alerts a failure when it first appears or changes, through `useNewFailureAlert`, and says nothing while the same failure repeats; a success re-arms it. A dismissed alert therefore stays closed while the failure lasts, and comes back only if it stops and happens again. An action the person takes (`useRun`, `act`) alerts each time it fails, as before. A toast's text wraps anywhere, so a long path never hides Dismiss.

Evidence: a session record from a newer Mesa failed every board look in 0.2.15, and its alert came back every two seconds after it was closed, its Dismiss off screen. `apps/desktop/src/lib/calls/useCommand.test.tsx` "a refreshing read alerts a failure once, and again only after it recovers".

## Amendment 2026-12-23: projects, agents and models share one searchable picker (#1578)

A project, an agent and a model are picked through `PickerField` (`components/controls/`), a row or a framed field that opens a Popover over shadcn's Command: search, Recent, then groups. This replaces the native select the Decision and the #131 amendment gave the project picker, and `NativeSelect` stays for short fixed lists. A project whose folder is gone is still a disabled row. A form that reads its fields with FormData adds a hidden input for the project, as the automation rule dialog does. `PickMenu` stays for a list opened by any trigger, with several ticked at once.

Evidence: the owner approved the picker on the design canvas of #1577 (2026-12-22), as project lists outgrew a menu without search.

## Amendment 2026-12-25: a shade for each surface, and picked apart from hover (#1731)

The dark theme's surfaces stood 0.02 to 0.045 apart in lightness, so the sidebar, side panes and cards read as one, and a picked row wore the same `--accent` as a hovered one. The theme keeps its cool neutral base and one colour per state, with these rules, each held by `apps/desktop/src/style.test.ts`:

- The content is `--background`; a pane or list beside it is `--panel`; the window's frame, the sidebar and its bars, is `--sidebar`, the furthest from the content.
- `--accent` is what the pointer or the arrows are on; `--picked` is what is chosen.
- Text, quiet text, state and tracker colours read at 4.5:1 on every surface and on the session cards' tints, in both themes and both colour-vision settings. `--input` (a field's edge), the unread mark and the focus ring show at 3:1. `--border` is a divider, not a field's edge, and has no floor.
- The archive confirmation's words are light on the light theme's darker ring.
