import { type ApiRequest, counted } from '@mesa/core/browser';
import { Link2, Share2 } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Label } from '@/components/ui/label';
import { day } from '@/features/sessions/share/shareWords';
import { RequestTemplatePanel } from './RequestTemplatePanel';
import { useRequestLink } from './useRequestLink';

export function RequestShareActions({
  request,
  project,
}: {
  request: ApiRequest;
  project?: string;
}) {
  const s = useRequestLink(request, project);
  const { preview, published, pending } = s;
  const revoking = s.mode === 'revoke';

  function label() {
    if (revoking) return pending ? 'Revoking...' : 'Revoke link';
    if (s.stale) return 'Review changes';
    if (published) return pending ? 'Copying...' : 'Copy link';
    if (!preview) return pending ? 'Preparing...' : 'Try again';
    if (pending) return 'Publishing...';
    return s.mode === 'copy' ? 'Publish and copy link' : 'Publish link';
  }

  return (
    <>
      <Button
        type="button"
        size="sm"
        variant="outline"
        className="rounded-r-none"
        onClick={() => s.open('share')}
      >
        <Share2 aria-hidden />
        Share
      </Button>
      <IconButton
        label="Copy link"
        icon={Link2}
        size="icon-sm"
        className="rounded-l-none border border-l-0 bg-card shadow-xs"
        onClick={() => s.open('copy')}
      />
      {s.mode && (
        <ActionDialog
          testId="request-link"
          size={revoking ? 'small' : 'medium'}
          title={revoking ? 'Revoke request link?' : published ? 'Shared request' : 'Share request'}
          description={
            revoking
              ? 'The link will stop working for everyone. People can keep drafts they already imported.'
              : published
                ? `This link expires on ${day(published.expiresAt)}. Later edits stay on this Mac.`
                : 'Review the exact template before it leaves this Mac. The host, authorization settings and body data stay here.'
          }
          error={s.error}
          cancel={published && !revoking ? 'Done' : 'Cancel'}
          onCancel={s.close}
          onSubmit={s.submit}
          submit={{
            testId: 'request-link-submit',
            label: label(),
            disabled: pending,
            variant: revoking ? 'destructive' : 'default',
          }}
          aside={
            published &&
            !revoking && (
              <Button type="button" variant="ghost" disabled={pending} onClick={s.confirmRevoke}>
                Revoke link
              </Button>
            )
          }
        >
          {preview && !revoking && (
            <>
              {s.stale && (
                <p role="status" className="text-sm font-medium">
                  {published
                    ? 'The draft changed. The previous link stays active until you revoke it or it expires.'
                    : 'The draft changed. Review the new template before publishing.'}
                </p>
              )}
              <div className="grid gap-1">
                <p className="text-sm font-medium">{preview.reads}.</p>
                <Muted className="break-all" size="xs">
                  Sealed on this Mac and stored at {preview.store} for{' '}
                  {counted(preview.days, 'day')}.
                </Muted>
              </div>
              {!published && !s.stale && (
                <div className="grid gap-1">
                  <Label>
                    <Checkbox
                      aria-label="Include route"
                      aria-describedby="request-route-warning"
                      checked={s.includePaths}
                      disabled={pending}
                      onCheckedChange={(checked) => s.setIncludePaths(checked === true)}
                    />
                    Include route
                  </Label>
                  <Muted id="request-route-warning" size="xs">
                    Paths can contain private IDs or keys. Check every segment before publishing.
                  </Muted>
                </div>
              )}
              <RequestTemplatePanel template={preview.template} />
            </>
          )}
        </ActionDialog>
      )}
    </>
  );
}
