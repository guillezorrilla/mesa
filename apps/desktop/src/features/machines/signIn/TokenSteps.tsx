import { Check, Copy } from 'lucide-react';
import { useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { IconButton } from '@/components/controls/IconButton';
import { usePlatform } from '@/lib/bridge/MesaRoot';

/** How the person makes a token at Atlassian. The page may have chosen all of it already, which Atlassian does not promise. */
export function TokenSteps(props: { url: string; scopes: string[]; uses: string[] }) {
  return (
    <ol className="list-decimal space-y-1.5 pl-5 text-sm">
      <li>
        On <ExternalLink href={props.url}>the page in your browser</ExternalLink>, press "Create API
        token with scopes".
      </li>
      <li>Choose Bitbucket, if it is not chosen yet.</li>
      <li>
        Check that its {props.scopes.length} permissions are chosen.
        <details className="mt-1 text-xs">
          <summary className="cursor-pointer text-muted-foreground">
            Show them, to choose them there
          </summary>
          <ul aria-label="Permissions" className="mt-1.5 divide-y rounded-lg border">
            {props.scopes.map((scope, index) => (
              <Scope key={scope} scope={scope} use={props.uses[index]} />
            ))}
          </ul>
        </details>
      </li>
      <li>Create it, copy it and paste it here, once.</li>
    </ol>
  );
}

function Scope({ scope, use }: { scope: string; use: string | undefined }) {
  const { clipboard } = usePlatform();
  const [copied, setCopied] = useState(false);
  return (
    <li className="flex items-center gap-2 py-1 pr-1 pl-3 text-xs">
      <div className="min-w-0 flex-1 select-text">
        <p className="break-words font-mono">{scope}</p>
        <p className="text-muted-foreground">{use}</p>
      </div>
      <IconButton
        label={`Copy ${scope}`}
        icon={copied ? Check : Copy}
        onClick={() => void clipboard.write(scope).then(() => setCopied(true))}
      />
    </li>
  );
}
