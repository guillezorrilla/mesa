import type { FoundFile } from '@mesa/core';
import { CutStartText } from '@/components/text/CutStartText';
import { MarkedText } from '@/components/text/MarkedText';
import { rangesWithin } from '@/lib/text/ranges';
import { cn } from '@/lib/utils';
import { fileIcon } from '../tree/fileIcon';
import { statusLook } from '../tree/fileStatus';

/** A found file on one line: its name, its folder dimmed and cut from the left, its git status. */
export function FoundFileLabel({ file }: { file: FoundFile }) {
  const { path, ranges } = file;
  const at = path.lastIndexOf('/') + 1;
  const [Icon, tone] = fileIcon(path);
  const look = statusLook(file);
  return (
    <>
      <Icon aria-hidden className={cn('size-4 shrink-0', tone)} />
      <span className={cn('max-w-[70%] shrink-0 truncate', look?.tone)}>
        <MarkedText text={path.slice(at)} ranges={rangesWithin(ranges, at)} letters />
      </span>
      <CutStartText
        text={path.slice(0, Math.max(at - 1, 0))}
        className="font-sans text-muted-foreground"
      >
        <MarkedText
          text={path.slice(0, Math.max(at - 1, 0))}
          ranges={rangesWithin(ranges, 0, at - 1)}
          letters
        />
      </CutStartText>
      {look?.letter && (
        <span
          role="img"
          aria-label={look.word}
          className={cn('shrink-0 font-mono text-xs', look.tone)}
        >
          {look.letter}
        </span>
      )}
    </>
  );
}
