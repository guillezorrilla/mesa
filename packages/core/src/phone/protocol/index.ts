// The pairing protocol (`@mesa/core/phone`): what the phone app bundles from core, and nothing else
// but the pure words, clip, local day, session state sets, prompt title, diff lines, push modes, agent
// names and logos, what a bot's item, Schedule, memory and group say, the General project's label, and the screen chrome filter its screens share with the desktop.

export { AGENT_LOGO_PATHS } from '../../agents/logos.js';
export { AGENT_LABELS, AGENT_NAMES, agentLabel } from '../../agents/names.js';
export { runSentence } from '../../agents/step-words.js';
export {
  EVERYONE,
  type GroupRow,
  groupRows,
  leadWords,
  listed,
  namedIn,
  workingWords,
} from '../../bots/group-words.js';
export {
  entryParts,
  type ItemEntry,
  itemStatus,
  itemStatusLabel,
  linkName,
  type Part,
  telling,
} from '../../bots/item-words.js';
export { lineDay, upkeepFailure, upkeepWords } from '../../bots/memory-words.js';
export {
  inTrouble,
  lookRuns,
  lookWhen,
  PRESETS,
  runWords,
  waitWords,
  wentWords,
} from '../../bots/schedule-words.js';
export { DIFF_START, type DiffLine, diffLines, noteLines } from '../../git/diff-lines.js';
export { relativeAgo, shortAgo } from '../../lib/ago.js';
export { clip } from '../../lib/clip.js';
export { excludedNote, money } from '../../lib/format.js';
export { nextAt, stamp } from '../../lib/when.js';
export { type TerminalColors, terminalPalette } from '../../profile/terminal-palettes.js';
export { BUCKET_LABELS, commentPlace } from '../../prs/buckets.js';
export { CHECK_STATES } from '../../prs/check-list.js';
export { REVIEW_WAYS } from '../../prs/defaults.js';
export { MERGE_LABELS, MERGE_METHODS, type MergeMethod } from '../../prs/merge-methods.js';
export {
  type QuestionAnswer,
  questionSteps,
  startQuestions,
} from '../../sessions/answer/draft.js';
export type { PromptQuestion } from '../../sessions/answer/pending.js';
export { promptTitle, typedAnswerHint } from '../../sessions/answer/title.js';
export { effortLabel, modelChoiceLabel } from '../../sessions/host/control-choices.js';
export { projectLabel } from '../../sessions/record/general.js';
export { botLabel, reportedWorkerState } from '../../sessions/record/labels.js';
export { BUSY_STATES, FINAL_STATES, WAITING_STATES } from '../../sessions/record/states.js';
export { withoutChrome } from '../../sessions/window/screen-chrome.js';
export { groupByStatus } from '../../tickets/status-groups.js';
export type { AgentLimits } from '../../usage/limits.js';
export { limitStatusText, limitTone, spanText } from '../../usage/limits.js';
export { PHONE_PUSH_LABELS, PHONE_PUSH_MODES } from '../away.js';
export type { PhoneAutomation } from './automations.js';
export type { PhoneBotGroup, PhoneGroup, PhoneGroupMember } from './bot-groups.js';
export type {
  PhoneBotMemory,
  PhoneBotRule,
  PhoneBotSchedule,
  PhoneMemoryLine,
} from './bot-pages.js';
export type { PhoneBot, PhoneBotItem, PhoneItemNeed } from './bots.js';
export type { ChangedFile, NoteDelivery, StatusFile } from './changes.js';
export { type Fetch, PairingError, type PairingInfo, pairingClient } from './client.js';
export type {
  GateAdvice,
  PhoneCrew,
  PhoneGate,
  PhoneMerge,
  PhoneTask,
  PhoneWorker,
} from './crew.js';
export type { MacPath } from './direct.js';
export { openMessage, sealMessage } from './envelope.js';
export type { PhoneNotice } from './inbox.js';
export { joinPairing, type PhonePairing, phoneKeys } from './join.js';
export { phoneLine } from './line.js';
export { formatPairingLink, parsePairingLink } from './link.js';
export { webSocketConnect } from './mailbox.js';
export type { NoticeKind } from './notice.js';
export type {
  PhoneCheck,
  PhoneDraft,
  PhonePr,
  PhonePrDetail,
  PhoneThread,
} from './prs.js';
export type { PhonePushes } from './pushes.js';
export { MacCallError, macCalls } from './requests.js';
export {
  type CallResult,
  callResults,
  type PhoneCall,
  type PhoneDetail,
  type PhonePrompt,
  type PhoneRow,
  REWATCH_MS,
  type ReplySegment,
  SESSION_REPLIES,
  type UpdateMessage,
  type WatchedSession,
} from './rpc.js';
export type { BotSaid } from './said.js';
export { hashOf, newKeyPair, newSecret, sideKeys } from './seal.js';
export type {
  PhoneConversation,
  PhoneTicket,
  PhoneTicketDetail,
  Place,
  StartCall,
  StartResult,
} from './start.js';
export {
  IMAGE_MAX,
  photoBudget,
  type QueuedMessage,
  type SendResult,
  type SessionAction,
} from './steer.js';
export type { PhoneStep } from './steps.js';
export type { PhoneDay, PhoneSessionUsage } from './usage.js';
