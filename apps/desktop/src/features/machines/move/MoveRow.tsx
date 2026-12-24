import { Muted } from '@/components/text/Muted';

export function MoveRow({ title, line }: { title: string; line: string }) {
  return (
    <div className="space-y-0.5 px-4 py-3 text-sm">
      <p className="break-words font-medium">{title}</p>
      <Muted size="xs" className="break-words">
        {line}
      </Muted>
    </div>
  );
}
