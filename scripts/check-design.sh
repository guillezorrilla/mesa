#!/bin/sh
# Fails when an app screen builds by hand what docs/design.md gives a shared part for.
# Tests and the shared parts themselves (components/) are left out.
set -eu
cd "$(dirname "$0")/.."
src=apps/desktop/src
failed=0
# $1: what to do instead; $2: the pattern; the rest: files that may, each with its reason below.
forbid() {
  say=$1 pattern=$2
  shift 2
  hits=$(git grep --untracked -nE "$pattern" -- "$src/*.tsx" ':!*.test.tsx' ":!$src/components" "$@" || [ $? = 1 ])
  [ -z "$hits" ] && return
  echo "$say (docs/design.md):"
  echo "$hits"
  failed=1
}
f=":!$src/features"
# The exceptions, by reason:
# a list or a picker that fills the window, without a form: QuickOpen, CommandPalette, StartChooser,
#   CloudProjectSwitcher, SourcePickerDialog, DiscoveryDialog, ReviewDialog
# a window with columns or its own head: SettingsDialog, BotDialogFrame, MachineDialog, TaskPanel, UsageDialog
# an offer or a tour with a picture: SlackOfferDialog, BotsTourDialog, PhoneBetaDialog
# only read, or saved as you go, so there is nothing to submit: HistoryDialog, KeyboardShortcutsDialog,
#   ManageViewsDialog, TicketSettingsDialog, SharedDialog, ShareDialog (while it reads), SharedNotice
# steps with buttons of their own: AddLogSourceDialog, ImportWorkspaceDialog
# a third answer, or no way out: ArchiveDialog, UpdateDialog
# the question ActionDialog itself asks: useTypedGuard
forbid 'a dialog built by hand: use ActionDialog' '<DialogContent|<DialogPrimitive' \
  "$f/files/quick/QuickOpen.tsx" "$f/search/CommandPalette.tsx" "$f/tickets/start/StartChooser.tsx" \
  "$f/logs/cloud/setup/CloudProjectSwitcher.tsx" "$f/projects/import/picker/SourcePickerDialog.tsx" \
  "$f/projects/discovery/DiscoveryDialog.tsx" "$f/worktrees/review/ReviewDialog.tsx" \
  "$f/settings/SettingsDialog.tsx" "$f/bots/dialogs/BotDialogFrame.tsx" "$f/machines/dialog/MachineDialog.tsx" \
  "$f/tasks/panel/TaskPanel.tsx" "$f/usage/UsageDialog.tsx" \
  "$f/bots/panel/connectors/slack/SlackOfferDialog.tsx" "$f/bots/tour/BotsTourDialog.tsx" \
  "$f/phone/PhoneBetaDialog.tsx" "$f/library/skill/HistoryDialog.tsx" \
  "$f/help/KeyboardShortcutsDialog.tsx" "$f/tasks/views/ManageViewsDialog.tsx" \
  "$f/tasks/TicketSettingsDialog.tsx" "$f/sessions/share/SharedDialog.tsx" \
  "$f/sessions/share/ShareDialog.tsx" "$f/sessions/share/opening/SharedNotice.tsx" \
  "$f/logs/local/sources/AddLogSourceDialog.tsx" "$f/projects/add/ImportWorkspaceDialog.tsx" \
  "$f/sessions/dialogs/ending/ArchiveDialog.tsx" "$f/update/UpdateDialog.tsx" \
  ":!$src/lib/window/useTypedGuard.tsx"
# The two searches keep a width of their own, and the task panel is dragged to its width.
forbid 'a width set by hand: use the size of the dialog' 'sm:max-w-' \
  "$f/files/quick/QuickOpen.tsx" "$f/search/CommandPalette.tsx" "$f/tasks/panel/TaskPanel.tsx"
forbid 'a spinner of its own: use Spinner or Working' '[^A-Za-z](Loader|Loader2|LoaderCircle)[^A-Za-z0-9]'
# The session controls cut their one line short.
forbid 'an error line of its own: use ErrorLine' '<p[ >][^>]*text-(destructive|state-failed)' \
  "$f/sessions/chat/controls/SessionControlsPanel.tsx"
forbid 'a heading in capitals: use sentence case' '<h[1-6][^>]*uppercase'
# A crew's Retry starts the worker again, and the guide's Later is a locked step, not a button.
forbid 'another word for it: Try again, Not now or Skip' \
  "(^ *|[>'\"] *)(Retry|Later|Maybe later|Skip for now|I'll do it later|Got it)( *[<'\"]|\$)" \
  "$f/company/guide/GuideRail.tsx"
[ "$failed" = 0 ] || exit 1
echo "one design"
