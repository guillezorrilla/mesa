import type { ProjectSort } from '@mesa/core';
import { Folders, Plus } from 'lucide-react';
import type { ComponentProps } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CountPill } from '@/components/figures/CountPill';
import { BotsGroup } from '@/features/bots/sidebar/BotsGroup';
import { AddProjectMenu, type ProjectAddRequest } from '@/features/projects/add/AddProjectMenu';
import { ProjectSortMenu } from '@/features/projects/sidebar/ProjectSortMenu';
import { SessionsSection } from '@/features/sessions/sidebar/SessionsSection';
import { SidebarGroup } from '@/features/sidebar/SidebarGroup';

/** The sidebar's one scroll: the bots, then the projects with their sessions inside. */
export function SidebarLists(
  props: ComponentProps<typeof SessionsSection> & {
    sort: ProjectSort;
    onSort: (sort: ProjectSort) => void;
    onAddProject: (request: ProjectAddRequest) => void;
  },
) {
  const { sort, onSort, onAddProject, ...section } = props;
  return (
    <>
      <BotsGroup
        view={section.view}
        onView={section.onView}
        // Asked where the person is: showing a sleeping session would wake it.
        onArchiveSession={(id) => section.onArchiveSessions?.([id])}
      />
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
          <>
            <ProjectSortMenu sort={sort} onSort={onSort} />
            <AddProjectMenu onSelect={onAddProject}>
              <IconButton label="Add project" icon={Plus} size="icon-xs" />
            </AddProjectMenu>
          </>
        )}
      >
        <SessionsSection {...section} />
      </SidebarGroup>
    </>
  );
}
