// The public interface of @mesa/core: the composition root, the real implementations of its
// seams, the result envelope, and the data types callers render. Everything else is internal.

export type { About, Attribution } from './about/about.js';
export type { ConfigSetting } from './agents/claude/config-settings.js';
export type { ContextReport } from './agents/claude/context-report.js';
export type { ClaudeHooksStatus } from './agents/claude/hooks.js';
export type { PlanUsage } from './agents/claude/plan-usage.js';
export type { UsageField, UsageForm } from './agents/claude/usage-form.js';
export type { HooksStatus } from './agents/hooks-service.js';
export type { SessionModel } from './agents/launch-flags.js';
export type { Agent, AgentCapabilityReport } from './agents/names.js';
export type { AgentModels, AgentModelsReport } from './agents/offered-models.js';
export type { AuditStatus } from './audit/status.js';
export type { AutomationRule, ListedAutomation, OpenPulls } from './automations/schema.js';
export type { AutomationStatus } from './automations/service.js';
export type { AutomationRun } from './automations/state.js';
export type { Advice, AdvisorCheck } from './bots/advice.js';
export type { BotApp, BotApps } from './bots/apps.js';
export type {
  Bot,
  BotAsks,
  BotAvatars,
  BotCheck,
  BotDetail,
  BotGoal,
  BotGoalState,
  BotMilestone,
  BotMode,
  BotNotice,
  BotPlace,
  BotPlaceGap,
  BotPreset,
  BotProactive,
  BotRuns,
  BotWait,
} from './bots/bots.js';
export type {
  BotGroup,
  GroupChat,
  GroupDetail,
  GroupEntry,
  GroupItem,
  GroupMessage,
  GroupRow,
  GroupTurn,
} from './bots/groups.js';
export type {
  BotFixes,
  BotItem,
  BotItemDetail,
  BotItems,
  FindingFix,
  FindingOutcome,
  ItemCommented,
  ItemGroup,
  ItemHanded,
  ItemNeed,
  ItemsChanged,
} from './bots/items.js';
export type { BotLook, LookEvery, LookSuggestion } from './bots/look.js';
export type {
  BotMemory,
  MemoryChange,
  MemoryEvery,
  MemoryLine,
  MemoryTook,
} from './bots/memory.js';
export type { PersonNeed } from './bots/needs.js';
export type { BotProposal, ProposalKind } from './bots/proposals.js';
export type {
  BotDashboard,
  BotEach,
  BotExport,
  BotFile,
  BotImportPlan,
  BotReport,
  BotUsage,
  ChatsClosed,
  DashboardVersion,
  FoundChat,
  FoundChats,
  HandedWork,
} from './bots/records.js';
export type { BotTeam, TeamMember } from './bots/team.js';
export type {
  BotNeed,
  BotSuggestion,
  BotSuggestions,
  BotTemplate,
  BotTemplates,
} from './bots/templates.js';
export type { CheckResult } from './checks/check-text.js';
export type { CommandReference } from './command-reference.js';
export type { SlashCommand } from './commands/catalog.js';
export type {
  CompanyCheck,
  CompanyFile,
  CompanyPart,
  CompanyPartId,
  CompanyScreen,
  CompanyServer,
  CompanySetup,
  CompanyStep,
  CompanyStepId,
  CompanyWelcome,
} from './company/setup.js';
export type { DailyResult } from './daily/service.js';
export type { ScopedContext } from './decisions/context.js';
export type { GuardrailCheck } from './decisions/guardrail.js';
export type { KeyProvider, KeyRow } from './decisions/keys.js';
export type { DecisionStatus } from './decisions/service.js';
export type { SiteMode } from './decisions/site-mode.js';
export type { Placed } from './decisions/supervision.js';
export type { DecisionsModel } from './decisions/types.js';
export type { DiagnosticReport } from './diagnostics/service.js';
export type { Check, DoctorReport } from './doctor/doctor.js';
export type { FeedbackInput } from './feedback/send.js';
export type {
  FileEntry,
  FileListing,
  FileMatches,
  FileSearch,
  FileStatus,
  FilesFound,
  FileTable,
  FoundFile,
  ShownFile,
  TableDelimiter,
  TextHit,
  TextRange,
} from './files/browse.js';
export type {
  FileChange,
  FileHead,
  FileLook,
  FileOpened,
  FoundEditor,
  WorkspaceFile,
} from './files/editor.js';
export type { FileLink } from './files/link.js';
export type { FilePreview } from './files/preview.js';
export type { GitBranchDiff } from './git/branch-diff.js';
export type { GitBranch, GitBranchAction } from './git/branches.js';
export type { GitCommit, GitPathAction } from './git/changes.js';
export type { DiffRow, GitDiff } from './git/diff.js';
export type { GitDiscard } from './git/discard.js';
export type { GhState } from './git/gh.js';
export type {
  GitBlame,
  GitBlameRange,
  GitCommitAction,
  GitComparison,
  GitGraph,
  GitGraphCommit,
  GitLog,
  GitLogCommit,
} from './git/history.js';
export type { GitFix } from './git/hook-fix.js';
export type { HunkPick } from './git/hunk.js';
export type { RepositoryInsight } from './git/insight.js';
export type { GitMessage, GitPullRequestText } from './git/message.js';
export type { ConflictHandoff } from './git/resolve.js';
export type { StashAction, StashCreated, StashEntry } from './git/stash.js';
export type { GitChange, GitOperation, GitStatus } from './git/status.js';
export type { GitSync, GitTracking } from './git/sync.js';
export type { ImpactReport, Moment, SessionImpact } from './impact/report.js';
export type { Marked } from './impact/service.js';
export type { InstallStatus, InstallSwitch } from './installs/service.js';
export type { InstructionRow } from './instructions/inventory.js';
export * from './lib/result.js';
export type {
  BotImprovement,
  BotImprovements,
  BotProposalLook,
  CompanyBot,
  CompanyBotLook,
  CompanyBots,
} from './library/bots.js';
export type {
  AskedAdoption,
  CompanyLibrary,
  GivenAccess,
  JoinedLibrary,
  LibraryAccess,
  LibraryDecided,
  LibraryFileChange,
  LibraryHost,
  LibraryInvitation,
  LibraryLook,
  LibraryPerson,
  LibraryVersion,
  MovedLibrary,
  OwnCopy,
  OwnCopyDiff,
  ProposalStands,
  StartedLibrary,
} from './library/library.js';
export type { CompanyNote, NoteProposalLook } from './library/notes.js';
export type { AskOwn, AskTurn, CloudAsk } from './logs/ask-history.js';
export type { CopyFormat } from './logs/copy.js';
export type { CloudDeploy, CloudDeploys } from './logs/deploys.js';
export type { CloudErrorGroup } from './logs/errors.js';
export type { GcloudAction } from './logs/gcloud-actions.js';
export type { CloudLogEntry, CloudWarning } from './logs/gcp.js';
export type { CloudSeverity, CloudView, GcpLogs } from './logs/gcp-config.js';
export type { EnvSuggestion } from './logs/gcp-envs.js';
export type { CloudProject, CloudProjectGroup } from './logs/gcp-projects.js';
export type { CloudService } from './logs/gcp-services.js';
export type { ErrorGroup } from './logs/groups.js';
export type { Incident, IncidentLink } from './logs/incidents.js';
export type { LogAsk } from './logs/message.js';
export type { LogLevel, ServerLogEntry } from './logs/parse.js';
export type { RequestLines } from './logs/request.js';
export type { LogSource } from './logs/source-id.js';
export type { MessagePart } from './logs/tokens.js';
export type { CloudVolume } from './logs/volume.js';
export type {
  CloudDeleted,
  CloudId,
  CloudLink,
  CloudPart,
  CloudStand,
  CodeAccount,
  CodeHost,
  CodeProject,
  CommitName,
  Machine,
  MachineCode,
  MachineConnect,
  MachineList,
  MachineRemoved,
  MachineSetup,
  MachineTest,
  SetupStep,
  SetupStepId,
  SignInLine,
  VaultCopy,
} from './machines/machine.js';
export type {
  MachineMove,
  MachineMoveEnd,
  MachineMovePart,
  MachineMovePlan,
  MachineMoveStep,
  MachineMoveUse,
} from './machines/move.js';
export type { MapSaved } from './map/service.js';
export type { DeliveryPlan } from './notifications/delivery-plan.js';
export type { InboxFix, InboxItem } from './notifications/inbox-items.js';
export type { PairStart, PhoneStatus } from './phone/pair.js';
export type { PushOutcome } from './phone/push.js';
export type { QueuedEntry } from './phone/serve/queue.js';
export type { PrEventList, PrEventsDelivered } from './pr-events/pr-event-delivery.js';
export type { Config } from './profile/config.js';
export type {
  MoveEnd,
  MovePlan,
  MoveReason,
  MoveUnit,
  ProjectMove,
} from './profile/move.js';
export type { ProfileInfo } from './profile/profile.js';
export type { ProfileRow } from './profile/profiles.js';
export type { Shortcuts } from './profile/shortcuts.js';
export type { Checkout } from './projects/checkout.js';
export type { DiscoveredProject } from './projects/discover.js';
export type { Project } from './projects/project-file.js';
export type { ProjectRow } from './projects/projects.js';
export type { ProjectSort } from './projects/sort.js';
export type { SavedPrompt } from './prompts/prompts.js';
export type { Bucket } from './prs/buckets.js';
export type { CheckedRun, CheckLog, PrChecks, PrComment, PrCreated } from './prs/checks.js';
export type { PrDefaults, ReviewMode } from './prs/defaults.js';
export type { MergeMethod, PrMergeMethod, PrMergeRules } from './prs/merge-methods.js';
export type { PrAnswer, PrDraft, PrFinding } from './prs/reader.js';
export type {
  KeptPrList,
  PrDetail,
  PrFileText,
  PrList,
  PrPatch,
  PrRow,
  PrSession,
  PrSetupRow,
  PrSince,
} from './prs/service.js';
export type { ReviewVoice } from './prs/voice.js';
export type { Recorded } from './receipts/recorder.js';
export type { ReceiptEntry } from './receipts/store.js';
export type { KeptReport, ReportList, ReportsDelivered } from './reports/report-delivery.js';
export type { Question } from './reports/reports.js';
export type { Answered } from './sessions/answer/answer.js';
export type { PendingPrompt, PromptOption, PromptQuestion } from './sessions/answer/pending.js';
export type { CrewRow } from './sessions/board/crew.js';
export type { CrewReport, ForeignRow, ManagedRow, SessionRow } from './sessions/board/rows.js';
export type { TreeRow } from './sessions/board/tree.js';
export type { DescendantResult } from './sessions/end/descendants.js';
export type { Removed } from './sessions/end/remove.js';
export type { StopOutcome } from './sessions/end/stop.js';
export type { ControlChange, SessionControls } from './sessions/host/controls.js';
export type { ChatFollowLine } from './sessions/host/live-chat.js';
export type {
  BrowserAnnotationInput,
  BrowserAnnotationPreview,
} from './sessions/input/browser-annotation.js';
export type { SessionImage } from './sessions/input/images.js';
export type { ListedNote, NotesSent, ReviewNote } from './sessions/input/review-notes.js';
export type { ReviewDelivery, SavedReview } from './sessions/input/reviews.js';
export type { Sent } from './sessions/input/send.js';
export type {
  ChatActivity,
  ChatAttachment,
  ChatItem,
  ChatMessage,
  ChatQueued,
  ChatRun,
  ChatStepLine,
  ChildReport,
  SessionChat,
} from './sessions/native/chat.js';
export type {
  DecisionDeliveryStatus,
  DeliveryStatus,
} from './sessions/native/decision-status.js';
export type { NativeDiscovery, NativeLive, NativeProject } from './sessions/native/discovery.js';
export type { ChatFileEdit } from './sessions/native/file-edits.js';
export type { NativeHistory, NativeHistoryRow } from './sessions/native/history.js';
export type { InstructionStatus } from './sessions/native/instructions.js';
export type { NativeResponse, SessionResponses } from './sessions/native/responses.js';
export type { ConversationSearch } from './sessions/native/search.js';
export type { EachResult } from './sessions/record/each.js';
export type { SessionRecord, SessionReview, View } from './sessions/record/record.js';
export type { SessionState } from './sessions/record/states.js';
export type { MergePreview, SessionMerge } from './sessions/service/merge.js';
export type {
  SharedConversation,
  SharedMessage,
  SharedRequestTemplate,
  SharedSessionSummary,
  SharedSummary,
} from './sessions/share/link.js';
export type {
  ShareAudience,
  ShareBucket,
  ShareBucketName,
  ShareConnected,
  ShareGuide,
  ShareGuideStep,
  SharePreview,
  ShareProvider,
  ShareRow,
  ShareStore,
  ShareStoreTest,
} from './sessions/share/share.js';
export type { ActivityKind } from './sessions/signals/activity.js';
export type { Supervision } from './sessions/signals/placements.js';
export type { DiscoveryAdoption } from './sessions/start/discovery-adopt.js';
export type { TmuxWindow } from './sessions/tmux/format.js';
export type { LeftoverServer } from './sessions/tmux/leftovers.js';
export type { AdvertisedUrl } from './sessions/window/advertised-urls.js';
export type { Attached } from './sessions/window/attach.js';
export type { GridGroup } from './sessions/window/grid-groups.js';
export type { SessionLog } from './sessions/window/output-log.js';
export type { SignInStatus } from './signin/status.js';
export type { SkillInventoryRow } from './skills/inventory.js';
export type { SkillSync } from './skills/sync.js';
export type {
  SlackAsk,
  SlackAskers,
  SlackGap,
  SlackPerson,
  SlackStatus,
} from './slack/slack.js';
export type { BrowseChild, BrowseResult } from './sources/browse.js';
export type {
  ClickupList,
  ClickupSavedView,
  ClickupWorkspace,
} from './sources/clickup-locations.js';
export type { GithubRepo } from './sources/github-repos.js';
export type { ImportResult } from './sources/import.js';
export type { ImportProgress } from './sources/import-progress.js';
export type { ImportListRow } from './sources/import-service.js';
export type { ItemSource } from './sources/items.js';
export type { JiraField, JiraIssue } from './sources/jira.js';
export type { Board, Filter } from './sources/jira-tickets.js';
export type {
  LinearCustomView,
  LinearCycle,
  LinearProject,
  LinearTeam,
} from './sources/linear-teams.js';
export type { SourceRow } from './sources/service.js';
export type { SourceId } from './sources/sources.js';
export type { OpenGate } from './tasks/gates.js';
export type { Gate, ItemActivity, Task } from './tasks/task-file.js';
export type {
  ListedTicket,
  TicketScope,
  TrackerColumn,
  TrackerScopes,
  TrackerTickets,
} from './tickets/across.js';
export type { TicketActivity, TicketChange } from './tickets/activity.js';
export type { ClickupDetail } from './tickets/clickup-provider.js';
export type { TicketDefaults } from './tickets/defaults.js';
export type { GithubDetail } from './tickets/github-provider.js';
export type { LinearDetail } from './tickets/linear-provider.js';
export type { ProviderId, TicketView, ViewInput, ViewQuery } from './tickets/providers.js';
export type { TicketStart } from './tickets/ticket-start.js';
export type { UpdateChannel } from './update/feeds.js';
export type {
  AgentLimits,
  PlanLimitsReport,
  PlanLimitWindow,
  ResetOutcome,
} from './usage/limits.js';
export type { UsageBreakdown, UsageReport, UsageTotals } from './usage/records.js';
export type { WeeklyRewind } from './usage/rewind.js';
export type { BasesWritten } from './vault/bases.js';
export type { CanvasData, CanvasNode } from './vault/canvas.js';
export type { VaultHealth } from './vault/health.js';
export type { VaultInventory } from './vault/inventory.js';
export type { VaultItem, VaultKind } from './vault/item.js';
export type { VaultLink } from './vault/links.js';
export type { ProjectContext } from './vault/mount/project-context.js';
export type { Opened, UnknownVault, VaultChoices } from './vault/obsidian.js';
export type { VaultPreview, VaultRead } from './vault/reader.js';
export type { VaultSearch } from './vault/search.js';
export type { SourcePassage, SourceReview, VaultMoved, VaultTidy } from './vault/tidy.js';
export type { VaultStatus } from './vault/vault.js';
export type { WorktreeDetails } from './worktrees/details.js';
export type { WorktreeAction } from './worktrees/facts.js';
export type { WorktreeRow } from './worktrees/inventory.js';
export type { WorktreePreview } from './worktrees/preview.js';
export type {
  RemovedWorktree,
  StalePreview,
  StaleRemoved,
  StaleWorktree,
  StaleWorktrees,
  Sweep,
  SweepPreview,
  WorktreeProgress,
} from './worktrees/stale.js';
