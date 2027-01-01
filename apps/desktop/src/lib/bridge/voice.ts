import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { VoiceHost } from './platform';

/** A voice that is kept on this Mac; undefined leaves macOS its own, which is one. Throws when there is none. */
function localVoice(all: readonly SpeechSynthesisVoice[]) {
  if (all.every((voice) => voice.localService)) return undefined;
  const local = all.filter((voice) => voice.localService);
  const voice = local.find((each) => each.default) ?? local[0];
  if (!voice) throw new Error('This Mac has no voice of its own. Add one in System Settings.');
  return voice;
}

/** Speech by macOS: read by the web view's voices, heard by the Rust `listen_*`. */
export const macVoice: VoiceHost = {
  speak: (parts, onEnd) => {
    const { speechSynthesis } = window;
    speechSynthesis.cancel();
    const voice = localVoice(speechSynthesis.getVoices());
    let left = parts.length;
    let stopped = false;
    const spoken = parts.map((text) => {
      const each = new SpeechSynthesisUtterance(text);
      if (voice) each.voice = voice;
      each.onend = each.onerror = () => {
        left -= 1;
        if (!left && !stopped) onEnd();
      };
      return each;
    });
    for (const each of spoken) speechSynthesis.speak(each);
    return () => {
      if (stopped || !left) return;
      stopped = true;
      speechSynthesis.cancel();
    };
  },
  listen: async ({ heard, ended }) => {
    const id = await invoke<number>('listen_start');
    const unlisten = await Promise.all([
      listen<string>(`listen://heard/${id}`, (event) => heard(event.payload)),
      listen<string | null>(`listen://end/${id}`, (event) => ended(event.payload)),
    ]);
    return () => {
      for (const stop of unlisten) stop();
      void invoke('listen_stop', { id });
    };
  },
  onLocked: (handler) => listen('mac://locked', () => handler()),
};
