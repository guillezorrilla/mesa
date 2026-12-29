import { Link2 } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

export function PasteLinkForm(props: {
  acting: boolean;
  onImport: (links: string[]) => Promise<boolean>;
}) {
  const [link, setLink] = useState('');
  return (
    <form
      className="flex flex-wrap items-center gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (link.trim())
          void props
            .onImport([link.trim()])
            .then((ran) => ran && setLink((current) => (current === link ? '' : current)));
      }}
    >
      <div className="relative min-w-0 flex-1">
        <Link2
          aria-hidden
          className="pointer-events-none absolute left-3 top-2.5 size-4 text-muted-foreground"
        />
        <Input
          aria-label="Link to import"
          placeholder="Web link or issue key"
          value={link}
          onChange={(event) => setLink(event.target.value)}
          className="bg-card pl-9"
        />
      </div>
      <Button type="submit" disabled={props.acting || !link.trim()}>
        {props.acting ? 'Importing...' : 'Add to project'}
      </Button>
    </form>
  );
}
