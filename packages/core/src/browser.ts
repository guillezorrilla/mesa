// What the app may bundle from core besides its types (`@mesa/core/browser`): pure modules with
// type imports only, so no Node code reaches the webview. The CLI reads the same from @mesa/core.

export { CONFIG_GROUPS, configSetting, readableName } from './agents/claude/config-settings.js';
export { parseContextReport } from './agents/claude/context-report.js';
export { parseUsageForm } from './agents/claude/usage-form.js';
export { CODEX_REVIEW_TITLE, HOOKS_UPDATE_DETAIL } from './agents/hooks-update.js';
export { MESA_SESSION_COMMANDS } from './agents/mesa-commands.js';
export {
  AGENT_CAPABILITIES,
  AGENT_EXECUTABLES,
  AGENT_LABELS,
  AGENT_NAMES,
  type Agent,
  ANTIGRAVITY_MODES,
  agentCapabilityReport,
  agentLabel,
  CLAUDE_PERMISSION_MODES,
  CODEX_APPROVAL_POLICIES,
  CODEX_SANDBOXES,
  DEFAULT_AGENT,
  modelLabel,
  supportsAgentCapability,
  supportsPlanStart,
} from './agents/names.js';
export { contextSize, offeredModel, offeredName } from './agents/offered-models.js';
export { AGENT_STATES } from './agents/states.js';
export type * from './api/automation.js';
export type * from './api/contract.js';
export type * from './api/investigation.js';
export type * from './api/library.js';
export type * from './api/runner.js';
export { cronFields } from './automations/cron.js';
export { cronWords, dayTime, describeAutomation } from './automations/describe.js';
export {
  MONITOR_CHANNEL,
  MONITOR_NAME,
  MONITOR_SERVER,
  type MonitorSource,
  monitorSources,
  validStatusScope,
} from './automations/monitor.js';
export {
  EVERYONE,
  type GroupRow,
  groupRows,
  leadWords,
  listed,
  namedIn,
  workingWords,
} from './bots/group-words.js';
export {
  entryParts,
  type ItemEntry,
  type ItemStatus,
  isPlanned,
  itemStatus,
  itemStatusLabel,
  linkName,
  type Part,
  telling,
} from './bots/item-words.js';
export { factOf, lineDay, tidied, upkeepFailure, upkeepWords } from './bots/memory-words.js';
export { mentioned } from './bots/mentions.js';
export {
  checkWords,
  ENDS,
  inTrouble,
  lookRuns,
  lookWhen,
  PRESETS,
  runWords,
  waitReason,
  waitWords,
} from './bots/schedule-words.js';
export { type BotLink, botUri, parseBotUri } from './bots/uri.js';
export { checkText } from './checks/check-text.js';
export { invocation } from './commands/invocation.js';
export { measuredText, siteMeasure } from './decisions/measured.js';
export { type SiteMode, siteMode } from './decisions/site-mode.js';
export { DECISION_SITES, type DecisionSite } from './decisions/sites.js';
export type { SystemOneProvider } from './decisions/systemone.js';
export { FEEDBACK_MAX } from './feedback/send.js';
export { parseFileTarget } from './files/file-target.js';
export { parseFileUri } from './files/uri.js';
export { hunkRange } from './git/hunk-range.js';
export { answeredBy, foldedText, type Moment, type SessionImpact } from './impact/report.js';
export { daysSince, relativeAgo, shortAgo, timeAgo } from './lib/ago.js';
export * from './lib/format.js';
export { wordSlug } from './lib/slug.js';
export { localClock, localDay, validLocalDay } from './lib/time.js';
export { clock, longDay, nextAt, sameDay, since, stamp } from './lib/when.js';
export { isLibraryInvitation } from './library/link.js';
export { answerParts } from './logs/answer.js';
export {
  cloudCopyText,
  cloudGroupSummary,
  consoleUrl,
  entryConsoleUrl,
  entryQuery,
  groupQuery,
} from './logs/cloud-copy.js';
export {
  cloudLevel,
  mappedProject,
  serviceRefOf,
  severityLabel,
  severityRank,
  splitMessage,
} from './logs/cloud-entry.js';
export { copyText, groupSummaryText } from './logs/copy.js';
export { deployName, deploysOf, startedAfter } from './logs/deploy-marks.js';
export { ENV_WORDS, joinEnvs } from './logs/env-names.js';
export { groupKey } from './logs/error-merge.js';
export { fieldStats } from './logs/facets.js';
export {
  quoted,
  type ServiceConfig,
  serviceClause,
  servicePaths,
} from './logs/filter-text.js';
export { entryGroup } from './logs/fix-goal.js';
export { LOGIN_COMMAND } from './logs/gcloud-actions.js';
export { ALL_ENVS, CLOUD_SEVERITIES } from './logs/gcp-config.js';
export { errorGroups, isMuted, muteKey } from './logs/groups.js';
export { incidentReasons, linkReason } from './logs/incidents.js';
export { jsonObject } from './logs/json-message.js';
export { logMessage, requestMessage } from './logs/message.js';
export { groupTerms, occurrenceRuns, plainTitle } from './logs/occurrences.js';
export { withOwn } from './logs/own-filters.js';
export { LEVEL_NAMES } from './logs/parse.js';
export { NO_ORGANIZATION, type ProjectRow, projectRows } from './logs/project-rows.js';
export { type QueryField, queryFields } from './logs/query-fields.js';
export { sinceTime } from './logs/since.js';
export { sourceId, sourceLabel, sourceStateText } from './logs/source-id.js';
export { stackView } from './logs/stack.js';
export { messageParts, namesRequest, requestIds } from './logs/tokens.js';
export { mapSession } from './map/map.js';
export { FINISHED_HOLD_MS } from './notifications/finished-hold.js';
export { PHONE_PUSH_LABELS, PHONE_PUSH_MODES } from './phone/away.js';
export { PHONE_BETA_URL } from './phone/beta.js';
export * from './phone/protocol/index.js';
export { linkQr } from './phone/qr.js';
export {
  COLOR_VISION_MODES,
  DEFAULT_APPEARANCE,
  DEFAULT_TERMINAL_PREFERENCES,
  INTERFACE_DENSITIES,
  INTERFACE_FONTS,
  INTERFACE_THEMES,
  SESSION_VIEWS,
  TERMINAL_APPS,
} from './profile/preferences.js';
export { profileSlug, profileVault, validProfileName } from './profile/profile-name.js';
export {
  bindingFor,
  boundKeys,
  DEFAULT_SHORTCUTS,
  FIXED_SHORTCUTS,
  shortcutFromKeys,
} from './profile/shortcuts.js';
export {
  currentTerminalTheme,
  lightTerminalOptions,
  TERMINAL_COLOR_GROUPS,
  TERMINAL_COLOR_KEYS,
  TERMINAL_PALETTE_CHOICES,
  TERMINAL_PRESET_IDS,
  TERMINAL_PRESETS,
  type TerminalColorKey,
  type TerminalColors,
  type TerminalPaletteChoice,
  terminalPalette,
} from './profile/terminal-palettes.js';
export { repositoryUrl } from './projects/project-url.js';
export { moveSession, orderSessions, withSessionOrder } from './projects/session-order.js';
export { commentPlace, threadProgress } from './prs/buckets.js';
export { REVIEW_WAYS } from './prs/defaults.js';
export { MERGE_LABELS, MERGE_METHODS, MERGE_WAYS } from './prs/merge-methods.js';
export { PR_CLIS } from './prs/provider.js';
export { PROMPT_ONLY, promptGuarded } from './prs/review-guard.js';
export { canPost, reviewing, reviewsOf } from './prs/review-sessions.js';
export { parseChangelog, RELEASE_GROUPS, type ReleaseNotes } from './release/notes.js';
export { type CommandId, type SearchHit, searchWorkspace } from './search/search.js';
export {
  type QuestionAnswer,
  questionSteps,
  startQuestions,
} from './sessions/answer/draft.js';
export { promptTitle, typedAnswerHint } from './sessions/answer/title.js';
export {
  KEEP_AWAKE_LABELS,
  KEEP_AWAKE_MODES,
  type KeepAwakeMode,
  wantsAwake,
} from './sessions/awake.js';
export { listedSession } from './sessions/board/listed.js';
export { descendantOrder } from './sessions/end/descendants.js';
export {
  type ControlChoice,
  controlChoices,
  effortLabel,
  modeChoice,
  modelChoiceLabel,
  startEfforts,
} from './sessions/host/control-choices.js';
export { followedSession } from './sessions/host/follow-actions.js';
export { inNextSend } from './sessions/input/next-send.js';
export { notesPrompt } from './sessions/input/notes-prompt.js';
export {
  NEW_SESSION,
  type NotesRecipient,
  notesRecipients,
} from './sessions/input/notes-recipients.js';
export { sumFileEdits } from './sessions/native/file-edits.js';
export { sessionFolder } from './sessions/record/folder.js';
export { GENERAL_PROJECT, projectLabel } from './sessions/record/general.js';
export * from './sessions/record/labels.js';
export * from './sessions/record/lifecycle.js';
export { sessionProjects } from './sessions/record/session-projects.js';
export { FINAL_STATES, WAITING_STATES } from './sessions/record/states.js';
export { parseSessionUri, sessionUri } from './sessions/record/uri.js';
export { isAppShareLink, isShareLink } from './sessions/share/link.js';
export { SEQUENCE } from './sessions/window/terminal-text.js';
export { GUIDELINES } from './skills/guidelines.js';
export { DESCENDANTS_CAP } from './sources/browse.js';
export { describeSource } from './sources/describe.js';
export { NOTES_MAX_ITEMS } from './sources/notes-limit.js';
export type { TicketDefaults } from './tickets/defaults.js';
export {
  groupByStatus,
  sameStatus,
  statusGroupId,
  statusOfGroup,
} from './tickets/status-groups.js';
export { type TicketStart, ticketBranch } from './tickets/ticket-start.js';
export { UPDATE_LINK } from './update/feeds.js';
export { costAlertText } from './usage/alert.js';
export { limitStatusText, limitTone, spanText } from './usage/limits.js';
export { matchesVaultFilter, VAULT_CATEGORIES, VAULT_KINDS } from './vault/item.js';
export { MAP_PATH } from './vault/layout.js';
export { branchLabel, worktreeName } from './worktrees/name.js';
