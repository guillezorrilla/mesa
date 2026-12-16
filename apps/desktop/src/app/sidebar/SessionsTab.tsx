import { Folders, Plus } from 'lucide-react';
import type { ComponentProps } from 'react';
import { CountPill } from '@/components/CountPill';
import { IconButton } from '@/components/IconButton';
import { BotsGroup } from '@/features/bots/sidebar/BotsGroup';
import { AddProjectMenu, type ProjectAddRequest } from '@/features/projects/AddProjectMenu';
import { SessionsSection } from '@/features/sessions/sidebar/SessionsSection';
import { SidebarGroup } from '@/features/sidebar/SidebarGroup';

/** The Sessions tab: the bots, then the projects with their sessions inside, in one scroll. */
export function SessionsTab(
  props: ComponentProps<typeof SessionsSection> & {
    onAddProject: (request: ProjectAddRequest) => void;
  },
) {
  const { onAddProject, ...section } = props;
  return (
    <>
      <BotsGroup view={section.view} onView={section.onView} />
      <SidebarGroup
        name="Projects"
        icon={Folders}
        className="mt-2"
        folded={
          <CountPill
            count={section.groups.visible.length}
            className="bg-muted text-muted-foreground"
          />
        }
        actions={() => (
          <AddProjectMenu onSelect={onAddProject}>
            <IconButton label="Add a project" icon={Plus} size="icon-xs" />
          </AddProjectMenu>
        )}
      >
        <SessionsSection {...section} />
      </SidebarGroup>
    </>
  );
}
