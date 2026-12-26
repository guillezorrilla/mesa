import { useState } from 'react';
import { FoldedText } from '@/components/text/FoldedText';
import { Muted } from '@/components/text/Muted';
import { useReviewRules } from './useReviewRules';

/** The score a finding needs to be written, and the voice comments are written in. */
export function ReviewRules({ project }: { project: string }) {
  const { defaults, voice } = useReviewRules(project);
  const [all, setAll] = useState(false);
  return (
    <>
      {defaults && <p>A finding is written only from a score of {defaults.bar} out of 10.</p>}
      {voice &&
        (voice.text?.trim() ? (
          <>
            <p>Comments are written in your voice:</p>
            <div className="grid gap-1 text-muted-foreground">
              <FoldedText text={voice.text.trim()} all={all} onAll={setAll} />
            </div>
          </>
        ) : (
          <Muted className="break-words">
            No voice yet. Describe how you write in{' '}
            <code className="break-all font-mono text-xs">{voice.path}</code>
          </Muted>
        ))}
    </>
  );
}
