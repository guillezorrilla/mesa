import type { LogAsk } from '@mesa/core';
import { errorGroups, isMuted, logMessage, sourceLabel } from '@mesa/core/browser';
import { Radio } from 'lucide-react';
import { useMemo, useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { PanelBody } from '@/features/sessions/pane/PanelBody';
import { useKept } from '@/lib/keptValue';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { useToggleSet } from '@/lib/useToggleSet';
import { clockTime, levelCounts, shownEntries } from '../shared/logLines';
import { useCopy } from '../shared/useCopy';
import { LogFilters } from './LogFilters';
import { LogsFooter } from './LogsFooter';
import { LogsMenu } from './LogsMenu';
import { LogsToolbar } from './LogsToolbar';
import { RequestView } from './request/RequestView';
import { useWholeRequest } from './request/useWholeRequest';
import { LogList } from './rows/LogList';
import { useRowActions } from './rows/useRowActions';
import { AddLogSourceDialog } from './sources/AddLogSourceDialog';
import { LogSourcePicker } from './sources/LogSourcePicker';
import { useMutes } from './useMutes';
import type { LogsActions } from './useSessionLogs';

/**
 * A session's Logs panel (CONTEXT.md, Logs panel): its project's local servers' entries under one
 * header row (source, levels, filter, Live, menu), Errors grouped, mutes, a request
 * filter, a request shown or sent across the project's sources; picked entries go to the agent
 * with an ask, or start a session.
 */
export function LogsPanel(props: { logs: LogsActions }) {
  const { watch } = props.logs;
  const mutes = useMutes(watch.project);
  // The text filter is kept per project too, so it is there after a restart.
  const [keptText, keepText] = useKept(watch.project && `mesa.logs.text.${watch.project}`);
  const text = keptText ?? '';
  const setText = (next: string) => keepText(next || undefined);
  const [request, setRequest] = useState<string>();
  const [picked, , setPicked] = useToggleSet();
  const [openGroups, toggleGroup] = useToggleSet();
  const [addingSource, setAddingSource] = useState(false);
  const entries = watch.entries ?? [];
  const visible = useMemo(
    () => entries.filter((entry) => !isMuted(entry, mutes.mutes)),
    [entries, mutes.mutes],
  );
  const shown = useMemo(
    () => shownEntries(visible, { level: watch.level, text, request }),
    [visible, watch.level, text, request],
  );
  const groups = useMemo(
    () => (watch.level === 'error' ? errorGroups(shown) : undefined),
    [watch.level, shown],
  );
  const source = watch.sources?.find((each) => each.id === watch.source);
  /** Sends `message` to the agent, or starts a session with it; true once it went. */
  const deliver = (message: string) => {
    if (!props.logs.takesPrompt) {
      props.logs.start(message);
      return true;
    }
    return props.logs.send(message);
  };
  const whole = useWholeRequest({ project: watch.project, sources: watch.sources, deliver });
  const pickSource = (id: string) => {
    setPicked(new Set());
    setRequest(undefined);
    whole.close();
    watch.pick(id);
  };
  /** Sends `keys`' entries with `asked`, or starts a session with them; true once they went. */
  const askAbout = (asked: LogAsk, keys: ReadonlySet<string>) =>
    deliver(
      logMessage({
        ask: asked,
        source: source ? sourceLabel(source) : (watch.source ?? 'server'),
        entries,
        picked: entries.flatMap((entry, at) => (keys.has(entry.key) ? [at] : [])),
        time: (entry) => clockTime(entry.time),
      }),
    );
  const { copy, copyGroup } = useCopy(source ? sourceLabel(source) : (watch.source ?? 'server'));
  const actions = useRowActions({
    takesPrompt: props.logs.takesPrompt,
    setPicked,
    setRequest,
    mute: mutes.add,
    askAbout,
    copy,
    copyGroup,
    showRequest: (id) => void whole.show(id),
    sendRequest: (id) => void whole.send(id),
  });
  /** The picked entries, in the stream's order. */
  const pickedEntries = () => entries.filter((entry) => picked.has(entry.key));
  return (
    <PanelBody
      label="Logs"
      className="@container"
      onKeyDown={(event) => {
        // Mod+C copies the picked lines, unless the person selected text to copy themselves.
        const typing = (event.target as HTMLElement).closest('input, textarea');
        if (
          pressed(event, 'Mod+C') &&
          picked.size &&
          !typing &&
          !window.getSelection()?.toString()
        ) {
          event.preventDefault();
          copy(pickedEntries(), 'paste');
        }
      }}
    >
      <LogsToolbar
        source={
          <LogSourcePicker
            sources={watch.sources}
            source={watch.source}
            onPick={pickSource}
            onAddSource={() => setAddingSource(true)}
            onOpen={() => void watch.refreshSources()}
          />
        }
        filters={
          <LogFilters
            level={watch.level}
            counts={levelCounts(visible)}
            text={text}
            request={request}
            onLevel={watch.setLevel}
            onText={setText}
            onClearRequest={() => setRequest(undefined)}
            onShowRequest={actions.onShowRequest}
            onSendRequest={actions.onSendRequest}
          />
        }
        live={
          <IconButton
            label={watch.live ? 'Live: new lines every 2 s (pause)' : 'Paused (go live)'}
            icon={Radio}
            active={watch.live}
            onClick={() => watch.setLive(!watch.live)}
          />
        }
        menu={
          <LogsMenu
            filter={text}
            mutes={mutes.mutes}
            onRefresh={() => void watch.refreshSources()}
            onAddSource={() => setAddingSource(true)}
            onMute={actions.onMute}
            onUnmute={mutes.remove}
            onHide={props.logs.hide}
          />
        }
      />
      {whole.shown ? (
        <RequestView
          request={whole.shown}
          label={whole.label}
          name={whole.name}
          onSend={(id) => void whole.send(id)}
          onClose={whole.close}
        />
      ) : (
        <LogList
          watch={watch}
          shown={shown}
          groups={groups}
          picked={picked}
          openGroups={openGroups}
          onOpenGroup={toggleGroup}
          actions={actions}
          onAddSource={() => setAddingSource(true)}
          onPickSource={pickSource}
        />
      )}
      {picked.size > 0 && (
        <LogsFooter
          picked={picked.size}
          takesPrompt={props.logs.takesPrompt}
          onAsk={(asked) => askAbout(asked, picked) && setPicked(new Set())}
          onCopy={(format) => copy(pickedEntries(), format)}
          onClear={() => setPicked(new Set())}
        />
      )}
      {addingSource && watch.project && (
        <AddLogSourceDialog
          project={watch.project}
          onFound={(id) => {
            setAddingSource(false);
            // Listed first, so the new source is picked rather than passed over as unknown.
            void watch.refreshSources().then(() => pickSource(id));
          }}
          onClose={() => setAddingSource(false)}
        />
      )}
    </PanelBody>
  );
}
