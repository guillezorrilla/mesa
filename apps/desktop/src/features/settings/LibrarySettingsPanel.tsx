import { Muted } from '@/components/Muted';
import { useCommand } from '@/lib/useCommand';
import { JoinedLibraryRows } from './library/JoinedLibraryRows';
import { NoLibrary } from './library/NoLibrary';
import { OwnCopyRow } from './library/OwnCopyRow';
import { SettingSection } from './SettingSection';

/** Company library: joining or starting one, and what this Mac has of it. */
export function LibrarySettingsPanel() {
  const status = useCommand('library.status');
  const library = status.data?.joined ? status.data : undefined;
  return (
    <>
      <SettingSection
        id="library"
        title="Shared skills"
        description="Skills your company shares. They arrive by themselves, and Mesa checks each version on this Mac."
      >
        {!status.data ? (
          <Muted>{status.error?.message ?? 'Reading the library...'}</Muted>
        ) : library ? (
          <JoinedLibraryRows library={library} onChanged={status.refresh} />
        ) : (
          <NoLibrary decided={status.data} onChanged={status.refresh} />
        )}
      </SettingSection>
      {library && library.drafts.length > 0 && (
        <SettingSection
          id="own-versions"
          title="Your versions"
          description="Skills you changed for this Mac. Nobody else has them until you propose them."
        >
          {library.drafts.map((draft) => (
            <OwnCopyRow
              key={draft.name}
              library={library}
              skill={draft.name}
              onChanged={status.refresh}
            />
          ))}
        </SettingSection>
      )}
    </>
  );
}
