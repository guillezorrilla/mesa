import type { CallResult } from '@mesa/core/phone';
import BookMarked from 'lucide-react-native/icons/book-marked';
import { use } from 'react';
import { ActionSheetIOS } from 'react-native';
import { HeaderButton } from '@/components/HeaderButton';
import { appendDraft } from './drafts';

/** Read the latest draft when the picker closes, even if a send rolled back in the meantime. */
export function PromptMenu({
  id,
  prompts,
}: {
  id: string;
  prompts: Promise<CallResult<'prompts'>['prompts']>;
}) {
  const saved = use(prompts);
  if (!saved.length) return null;
  const open = () =>
    ActionSheetIOS.showActionSheetWithOptions(
      {
        title: 'Insert a saved prompt',
        options: [...saved.map((prompt) => prompt.name), 'Cancel'],
        cancelButtonIndex: saved.length,
      },
      (index) => {
        const prompt = saved[index];
        if (prompt) appendDraft(id, prompt.text);
      },
    );
  return <HeaderButton icon={BookMarked} label="Saved prompts" onPress={open} />;
}
