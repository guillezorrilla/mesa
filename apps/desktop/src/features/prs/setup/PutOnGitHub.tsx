import { CloudUpload } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { useNoOrigin } from './useNoOrigin';

/**
 * The call to put a project that has no origin on GitHub or Bitbucket, opening its setup
 * (PrSetupScreen): a banner, a quiet line, or the button alone. Nothing for a project with one.
 */
export function PutOnGitHub(props: { project: string; shape: 'banner' | 'line' | 'button' }) {
  const noOrigin = useNoOrigin(props.project);
  const navigate = useNavigate();
  if (!noOrigin || !navigate) return null;
  const button = (
    <Button
      size="sm"
      variant={props.shape === 'banner' ? 'default' : 'outline'}
      onClick={() => navigate({ kind: 'prs-setup', project: props.project })}
    >
      <CloudUpload aria-hidden />
      Put it on GitHub
    </Button>
  );
  if (props.shape === 'button') return button;
  if (props.shape === 'line')
    return (
      <div data-testid="put-on-github" className="flex items-center gap-3">
        <Muted size="xs">{props.project} is only on this Mac.</Muted>
        {button}
      </div>
    );
  return (
    <section
      data-testid="put-on-github"
      aria-label={`Put ${props.project} on GitHub or Bitbucket`}
      className="flex items-center gap-4 rounded-lg border bg-card px-4 py-3"
    >
      <div className="min-w-0 flex-1 space-y-0.5">
        <p className="font-medium text-sm">Put {props.project} on GitHub or Bitbucket</p>
        <Muted size="xs">
          It is only on this Mac: its folder has no origin, so it has no pull requests and nothing
          to push to.
        </Muted>
      </div>
      {button}
    </section>
  );
}
