import { FolderSearch } from 'lucide-react';
import { CenteredState } from '@/components/status/CenteredState';
import { Button } from '@/components/ui/button';

/** The way to the project's own tests of this request. The lookup only reads the checkout. */
export function RepositoryTests({ find }: { find?: () => void }) {
  return (
    <CenteredState
      icon={FolderSearch}
      title="Repository tests"
      message="Find tests in the selected checkout by this request's method and path. The lookup runs no repository code, and new tests wait for your approval."
      action={
        <Button type="button" size="sm" variant="outline" onClick={find} disabled={!find}>
          Find repository tests
        </Button>
      }
    />
  );
}
